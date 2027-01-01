-- Logical storage includes UTF-8 envelope, subject, body and 256 bytes per record.
CREATE TABLE IF NOT EXISTS mailbox_plans (
    code TEXT PRIMARY KEY,
    corporate BOOLEAN NOT NULL,
    quota_bytes BIGINT NOT NULL CHECK (quota_bytes > 0),
    monthly_cents INTEGER CHECK (monthly_cents >= 0),
    currency CHAR(3),
    CHECK ((monthly_cents IS NULL) = (currency IS NULL)),
    UNIQUE (code, corporate)
);
INSERT INTO mailbox_plans(code,corporate,quota_bytes) VALUES
    ('free',false,1073741824), ('plus',false,10737418240),
    ('business',true,26843545600), ('business_plus',true,107374182400)
ON CONFLICT DO NOTHING;

CREATE TABLE IF NOT EXISTS hosted_mailboxes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    organization_id UUID UNIQUE REFERENCES organizations(id) ON DELETE CASCADE,
    corporate BOOLEAN GENERATED ALWAYS AS (organization_id IS NOT NULL) STORED,
    plan TEXT NOT NULL,
    handle TEXT UNIQUE CHECK (handle ~ '^[a-z][a-z0-9_-]{1,30}[a-z0-9]$' AND handle NOT LIKE 'mb-%'),
    used_bytes BIGINT NOT NULL DEFAULT 0 CHECK (used_bytes >= 0),
    CHECK (num_nonnulls(user_id,organization_id)=1),
    FOREIGN KEY (plan,corporate) REFERENCES mailbox_plans(code,corporate)
);
CREATE TABLE IF NOT EXISTS hosted_messages (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    mailbox_id UUID NOT NULL REFERENCES hosted_mailboxes(id) ON DELETE CASCADE,
    sender TEXT NOT NULL,
    recipient TEXT NOT NULL,
    subject TEXT NOT NULL,
    body TEXT NOT NULL,
    source TEXT NOT NULL CHECK(source IN ('internal','mta')),
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    size_bytes BIGINT GENERATED ALWAYS AS
        (256::bigint + octet_length(sender) + octet_length(recipient) + octet_length(subject) + octet_length(body)) STORED
);
CREATE INDEX IF NOT EXISTS hosted_inbox ON hosted_messages(mailbox_id,id DESC);

CREATE OR REPLACE FUNCTION provision_hosted_mailbox() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_TABLE_NAME = 'users' THEN
        INSERT INTO hosted_mailboxes(user_id,plan) VALUES(NEW.id,'free');
    ELSE
        INSERT INTO hosted_mailboxes(organization_id,plan) VALUES(NEW.id,'business');
    END IF;
    RETURN NEW;
END $$;
CREATE OR REPLACE TRIGGER create_personal_mailbox AFTER INSERT ON users
    FOR EACH ROW EXECUTE FUNCTION provision_hosted_mailbox();
CREATE OR REPLACE TRIGGER create_shared_mailbox AFTER INSERT ON organizations
    FOR EACH ROW EXECUTE FUNCTION provision_hosted_mailbox();
INSERT INTO hosted_mailboxes(user_id,plan) SELECT id,'free' FROM users
    ON CONFLICT (user_id) DO NOTHING;
INSERT INTO hosted_mailboxes(organization_id,plan) SELECT id,'business' FROM organizations
    ON CONFLICT (organization_id) DO NOTHING;
