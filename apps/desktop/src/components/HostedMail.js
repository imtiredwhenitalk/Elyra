export function hostedMail({ call, button, row, field, element }) {
  const panel = element("section", "");
  const content = element("div", "");
  const controls = row();
  panel.append(element("h3", "Hosted mail"), controls, content);

  async function load(admin = false) {
    const data = await call(admin ? "mail_admin" : "mailboxes");
    controls.replaceChildren(button("My mailboxes", () => load()));
    if (data.admin) controls.append(button("Mail administration", () => load(true)));
    content.replaceChildren(element("p", admin
      ? "Storage plans · Changes apply immediately. Billing is disabled."
      : "Personal mail defaults to E2EE. Verify both keys in Elyra Shield first. Addresses and delivery times remain visible. Organization mail is shared and unencrypted."));
    for (const box of data.mailboxes) {
      const mailbox = box.id;
      const section = element("section", "");
      section.style.overflowWrap = "anywhere";
      const meter = element("meter", "");
      meter.max = box.quota_bytes;
      meter.value = box.used_bytes;
      meter.setAttribute("aria-label", "Storage used by " + box.address);
      section.append(element("h4", box.name + " · " + box.address),
        row(meter, element("span", box.plan + " · " + box.used_bytes.toLocaleString()
          + " bytes / " + box.quota_bytes / 2 ** 30 + " GiB")));
      content.append(section);
      if (admin) {
        const plans = element("select", "");
        plans.setAttribute("aria-label", "Plan for " + box.address);
        for (const plan of data.plans.filter(p => p.corporate === Boolean(box.organization_id))) {
          plans.add(new Option(plan.code + " · " + plan.quota_bytes / 2 ** 30 + " GiB", plan.code));
        }
        plans.value = box.plan;
        section.append(row(plans, button("Apply plan", async () => {
          await call("plan", { mailbox, plan: plans.value });
          await load(true);
          return "Plan updated.";
        })));
        continue;
      }
      if (!box.reserved && box.role === "owner") {
        const username = field("Permanent username", 32);
        section.append(row(username, element("span", "@" + data.domain), button("Reserve address", async () => {
          const value = username.value.trim().toLowerCase();
          if (!window.confirm("Permanently reserve " + value + "@" + data.domain + "?")) return;
          const result = await call("reserve", { mailbox, username: value });
          await load();
          return "Reserved " + result.address;
        })));
      }
      const inbox = element("div", "");
      const writable = box.role !== "member";
      async function read(before) {
        const messages = await call("inbox", { mailbox, before });
        inbox.replaceChildren();
        for (const msg of messages) {
          const item = element("details", "");
          const sealed = msg.source === "internal" && msg.subject === "[Elyra E2EE v1]";
          const body = element("p", sealed ? "" : msg.body);
          body.style.whiteSpace = "pre-wrap";
          const heading = element("summary", (sealed ? "Encrypted envelope · Not verified" : msg.subject) + " · " + msg.sender);
          item.append(heading,
            element("small", new Date(msg.received_at).toLocaleString()
              + (msg.source === "mta" ? " · Unverified sender" : " · Internal")
              + (sealed ? "" : " · No E2EE")), body);
          if (sealed) {
            const decrypt = button("Verify and decrypt", async () => {
              const opened = await call("open_encrypted", {
                from: msg.sender, to: msg.recipient, envelope: msg.body,
              });
              if (!item.open || !item.isConnected) return "Message closed.";
              heading.textContent = "Verified · " + opened.subject + " · " + msg.sender;
              body.textContent = opened.body;
              decrypt.hidden = true;
              return "Signature verified. Message decrypted locally.";
            });
            item.append(decrypt);
            item.addEventListener("toggle", () => {
              if (item.open) return;
              body.textContent = "";
              heading.textContent = "Encrypted envelope · Not verified · " + msg.sender;
              decrypt.hidden = false;
            });
          }
          if (writable) item.append(button("Delete message", async () => {
            if (!window.confirm("Permanently delete this message from this mailbox?")) return;
            await call("delete_message", { mailbox, message: msg.id });
            await load();
            return "Message deleted. Storage updated.";
          }));
          inbox.append(item);
        }
        if (messages.length === 25) inbox.append(button("Older messages", () => read(messages.at(-1).id)));
        if (!messages.length) inbox.append(element("p", "No messages on this page."));
        return "Inbox refreshed.";
      }
      const actions = row(element("span", box.role), button("Inbox", () => read()));
      section.append(actions, inbox);
      if (writable) {
        const draft = element("div", "");
        draft.hidden = true;
        const to = field("Recipient address", 254);
        const subject = field("Subject", 200);
        const body = element("textarea", "");
        body.placeholder = "Message";
        body.setAttribute("aria-label", body.placeholder);
        body.rows = 5;
        body.style.width = "100%";
        actions.append(button("Compose", () => { draft.hidden = !draft.hidden; }));
        const mode = element("select", "");
        mode.setAttribute("aria-label", "Delivery protection");
        if (!box.organization_id) mode.add(new Option("E2EE · verified personal Elyra address", "encrypted"));
        mode.add(new Option("No E2EE · readable on server", "plain"));
        const send = button("Send from " + box.address, async () => {
          const encrypted = mode.value === "encrypted";
          const request = { mailbox, to: to.value.trim().toLowerCase(), subject: subject.value, body: body.value };
          if (encrypted) {
            if (!request.to.endsWith("@" + data.domain)) throw Error("E2EE requires a personal address on " + data.domain);
            await call("send_encrypted", { ...request, from: box.address });
          } else {
            if (!window.confirm("Send without E2EE? The server can read this subject and message.")) return "Sending cancelled.";
            await call("send", request);
          }
          to.value = subject.value = body.value = "";
          mode.selectedIndex = 0;
          draft.hidden = true;
          return encrypted ? "End-to-end encrypted message delivered." : "Message accepted without E2EE.";
        });
        draft.append(mode, row(to, subject), body, send);
        section.append(draft);
      }
    }
    return admin ? "Mail administration loaded." : "Mailboxes refreshed.";
  }
  controls.append(button("My mailboxes", () => load()));
  return panel;
}
