-- Keep past game references, but retire access through the former provider.
DELETE FROM qk_sessions WHERE uid IN (SELECT id FROM qk_users WHERE traq_id IS NOT NULL);
ALTER TABLE qk_users DROP COLUMN traq_id, ADD COLUMN email_verified boolean NOT NULL DEFAULT false;
CREATE TABLE qk_auth_identities (
    uid text NOT NULL REFERENCES qk_users,
    provider text NOT NULL,
    subject text NOT NULL,
    PRIMARY KEY (provider, subject),
    UNIQUE (uid, provider)
);
CREATE VIEW qk_credentials AS
    SELECT u.*, COALESCE((SELECT json_object_agg(provider, subject)
        FROM qk_auth_identities WHERE uid=u.id), '{}'::json) AS identities
    FROM qk_users u;
