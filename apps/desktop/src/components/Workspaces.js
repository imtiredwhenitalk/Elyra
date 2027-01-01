import { invoke } from "../services/tauri.js";
import { hostedMail } from "./HostedMail.js";

const call = (action, data = {}) => invoke("cloud_workspace", { request: { action, ...data } });
const element = (tag, text) => {
  const node = document.createElement(tag);
  node.textContent = text;
  return node;
};

export function renderWorkspaces(user) {
  const root = document.querySelector("#workspaces");
  if (!root) return;
  root.disabled = false;
  const content = element("div", "");
  const notice = element("p", "");
  notice.setAttribute("role", "status");
  notice.className = "settings-note";
  root.replaceChildren(element("legend", "Personal & organization workspaces"), notice, content);
  if (!user) {
    notice.textContent = "Local mail stays private. Sign in to Elyra Cloud to manage organizations.";
    return;
  }
  const active = () => content.isConnected;
  async function run(task) {
    if (!active() || root.disabled) return;
    root.disabled = true;
    notice.textContent = "Contacting Elyra Cloud…";
    try {
      const result = await task();
      notice.textContent = typeof result === "string" ? result : "Membership does not share your personal mailbox or Vault.";
    } catch (error) {
      notice.textContent = error.message || String(error);
    } finally {
      if (active()) root.disabled = false;
    }
  }
  function button(label, task) {
    const node = element("button", label);
    node.type = "button";
    node.className = "ghost-button";
    node.addEventListener("click", () => run(task));
    return node;
  }
  function field(placeholder, limit) {
    const node = document.createElement("input");
    node.placeholder = placeholder;
    node.maxLength = limit;
    node.setAttribute("aria-label", placeholder);
    return node;
  }
  function row(...children) {
    const node = element("div", "");
    node.className = "workspace-row";
    node.append(...children);
    return node;
  }
  async function change(action, data) {
    await call(action, data);
    if (active()) await load();
  }
  async function showMembers(space, panel) {
    const org = space.id;
    const people = await call("members", { org });
    panel.replaceChildren();
    for (const person of people) {
      const target = { org, user: person.user_id };
      const entry = row(element("span", person.display_name + " · " + person.role +
        (person.pending ? " · invited" : "")), element("code", person.user_id));
      if (space.role === "owner" && person.role !== "owner" && !person.pending) {
        const role = person.role === "admin" ? "member" : "admin";
        entry.append(button("Make " + role, async () => {
          await call("change_role", { ...target, role });
          await showMembers(space, panel);
        }));
      }
      if (person.user_id !== user.id && person.role !== "owner" &&
          (space.role === "owner" || (space.role === "admin" && person.role === "member"))) {
        entry.append(button(person.pending ? "Cancel invitation" : "Remove", async () => {
          if (!window.confirm("Remove " + person.display_name + " from " + space.name + "?")) return;
          await call("remove", target);
          await showMembers(space, panel);
        }));
      }
      panel.append(entry);
    }
    if (space.role !== "member") {
      const id = field("Elyra user ID", 36);
      const role = document.createElement("select");
      role.setAttribute("aria-label", "Invitation role");
      role.add(new Option("Member", "member"));
      if (space.role === "owner") role.add(new Option("Admin", "admin"));
      panel.append(row(id, role, button("Invite", async () => {
        if (!/^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/i.test(id.value.trim())) {
          throw new Error("Enter the user ID from their workspace settings.");
        }
        await call("invite", { org, user: id.value.trim(), role: role.value });
        await showMembers(space, panel);
      })));
    }
  }
  async function load() {
    const spaces = await call("list");
    if (!active()) return;
    const name = field("Organization name", 100);
    content.replaceChildren(row(element("b", "Personal · " + user.displayName), element("code", user.id)),
      row(name, button("Create organization", () => {
        if (!name.value.trim()) throw new Error("Enter an organization name.");
        return change("create", { name: name.value.trim() });
      })));
    for (const space of spaces.filter(item => item.kind === "organization")) {
      const org = space.id;
      const panel = element("div", "");
      panel.className = "workspace-members";
      const head = row(element("b", space.name + " · " + space.role), element("code", org));
      if (space.pending) {
        head.append(element("span", "Invitation"), button("Accept", () => change("accept", { org })));
      } else {
        head.append(button("Members", () => showMembers(space, panel)));
      }
      if (space.role !== "owner") {
        head.append(button(space.pending ? "Decline" : "Leave", () => {
          if (space.pending || window.confirm("Leave " + space.name + "?")) {
            return change("remove", { org, user: user.id });
          }
        }));
      }
      content.append(head, panel);
    }
  }
  notice.textContent = "Use your Elyra user ID for invitations. Only accept organizations you recognize.";
  root.append(button("Load or refresh workspaces", load));
  root.append(hostedMail({ call, button, row, field, element }));
}
