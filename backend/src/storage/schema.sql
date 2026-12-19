-- Version 5. Milliseconds are UTC, as on the wire. JSON is used for engine
-- state and variable-format documents. Unlike jsonb it preserves escaped NUL.
CREATE TABLE qk_schema (version integer PRIMARY KEY);
INSERT INTO qk_schema VALUES (5);

CREATE TABLE qk_users (
    id text PRIMARY KEY, handle text NOT NULL, name text NOT NULL,
    email bytea NOT NULL, password_hash text NOT NULL, traq_id text UNIQUE,
    created_ms bigint NOT NULL, deleted boolean NOT NULL, suspended boolean NOT NULL,
    icon json NOT NULL, icon_id text, icon_png bytea, prefs json NOT NULL, privacy json NOT NULL,
    favorite text NOT NULL, bio json NOT NULL
);
CREATE UNIQUE INDEX qk_handle ON qk_users(handle) WHERE handle <> '';
CREATE UNIQUE INDEX qk_email ON qk_users(email) WHERE email <> ''::bytea;
CREATE TABLE qk_sessions (
    digest text PRIMARY KEY, uid text NOT NULL REFERENCES qk_users, expires_ms bigint NOT NULL
);
CREATE INDEX ON qk_sessions(uid);
CREATE INDEX ON qk_sessions(expires_ms);

CREATE TABLE qk_rooms (
    id text PRIMARY KEY, host text NOT NULL REFERENCES qk_users,
    finished boolean NOT NULL, access text NOT NULL, modified_ms bigint NOT NULL,
    state json NOT NULL, turn_summary json
);
CREATE INDEX qk_live ON qk_rooms(id) WHERE NOT finished;
CREATE TABLE qk_chat (
    room text REFERENCES qk_rooms ON DELETE CASCADE, position integer, uid text NOT NULL REFERENCES qk_users,
    sent_ms bigint NOT NULL, body text NOT NULL, spectators boolean NOT NULL,
    PRIMARY KEY(room,position)
);
CREATE INDEX ON qk_chat(uid);
CREATE TABLE qk_invitations (
    room text REFERENCES qk_rooms ON DELETE CASCADE, uid text REFERENCES qk_users,
    PRIMARY KEY(room,uid)
);
CREATE INDEX ON qk_invitations(uid);
CREATE TABLE qk_templates (
    uid text REFERENCES qk_users, id text, position integer NOT NULL, settings json NOT NULL,
    PRIMARY KEY(uid,id)
);

-- seq records commit order even for simultaneous finishes or clock adjustments.
CREATE TABLE qk_matches (
    room text PRIMARY KEY REFERENCES qk_rooms, seq bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    finished_ms bigint NOT NULL, preset text NOT NULL, label json NOT NULL,
    ranked boolean NOT NULL, official boolean NOT NULL, team boolean NOT NULL,
    plays bigint, people integer NOT NULL, has_bot boolean NOT NULL
);
CREATE INDEX ON qk_matches(finished_ms);
-- Actor IDs include bots. Position is the stable order within a tie.
CREATE TABLE qk_results (
    room text REFERENCES qk_matches, position integer, actor text NOT NULL, place integer,
    match_seq bigint NOT NULL REFERENCES qk_matches(seq),
    won boolean NOT NULL, departed boolean NOT NULL, delta bigint, points bigint,
    PRIMARY KEY(room,position)
);
CREATE INDEX ON qk_results(actor,match_seq DESC) INCLUDE (room,won);
CREATE TABLE qk_hands (
    room text REFERENCES qk_matches, step bigint, actor text NOT NULL, number text NOT NULL,
    cards text NOT NULL, prime boolean NOT NULL, penalty boolean NOT NULL,
    went_out boolean NOT NULL, factors boolean NOT NULL, used_joker boolean NOT NULL,
    revolution boolean NOT NULL, cut boolean NOT NULL, after_draw boolean NOT NULL,
    PRIMARY KEY(room,step)
);
CREATE INDEX ON qk_hands(number,room) WHERE NOT penalty;
CREATE TABLE qk_encounters (
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, uid text NOT NULL REFERENCES qk_users,
    at_ms bigint NOT NULL, kind text NOT NULL, number text NOT NULL, prime boolean NOT NULL,
    cards text NOT NULL, link text NOT NULL, hnp boolean NOT NULL, discovery boolean NOT NULL
);
CREATE INDEX ON qk_encounters(uid,seq);
CREATE INDEX ON qk_encounters(uid,number,seq);
CREATE UNIQUE INDEX ON qk_encounters(uid,number) WHERE hnp;
CREATE INDEX ON qk_encounters(uid,number,seq DESC) WHERE prime AND length(number)<=3;
CREATE INDEX ON qk_encounters(uid,number) WHERE kind='play' AND prime AND octet_length(cards)=2;
CREATE TABLE qk_discoveries (number text PRIMARY KEY, uid text NOT NULL REFERENCES qk_users);
CREATE TABLE qk_ratings (
    uid text REFERENCES qk_users, category text, rating double precision NOT NULL,
    deviation double precision NOT NULL, volatility double precision NOT NULL, games bigint NOT NULL,
    PRIMARY KEY(uid,category)
);
CREATE TABLE qk_awards (uid text REFERENCES qk_users, badge text, at_ms bigint NOT NULL, PRIMARY KEY(uid,badge));
CREATE TABLE qk_hall (room text PRIMARY KEY REFERENCES qk_matches);
-- Kept for legacy imports and deletion on account withdrawal only.
CREATE TABLE qk_stars (uid text REFERENCES qk_users, room text REFERENCES qk_matches, PRIMARY KEY(uid,room));
CREATE INDEX ON qk_stars(room);
CREATE TABLE qk_notes (
    uid text REFERENCES qk_users, room text REFERENCES qk_rooms, step bigint,
    position integer NOT NULL, note json NOT NULL, PRIMARY KEY(uid,room,step)
);

CREATE TABLE qk_follows (
    follower text REFERENCES qk_users, followed text REFERENCES qk_users, PRIMARY KEY(follower,followed)
);
CREATE INDEX ON qk_follows(followed);
CREATE TABLE qk_notices (
    id text PRIMARY KEY, uid text NOT NULL REFERENCES qk_users,
    seq bigint GENERATED ALWAYS AS IDENTITY, kind text NOT NULL, path text NOT NULL,
    message text NOT NULL, at_ms bigint NOT NULL, seen boolean NOT NULL
);
CREATE INDEX ON qk_notices(uid,seq);
CREATE INDEX ON qk_notices(path) WHERE kind='follow';
CREATE TABLE qk_clubs (
    id text PRIMARY KEY, seq bigint GENERATED ALWAYS AS IDENTITY, owner text NOT NULL REFERENCES qk_users,
    name text NOT NULL, description json NOT NULL, admission json NOT NULL
);
CREATE TABLE qk_members (
    club text REFERENCES qk_clubs ON DELETE CASCADE, uid text REFERENCES qk_users,
    pending boolean NOT NULL, position integer NOT NULL, PRIMARY KEY(club,uid)
);
CREATE INDEX ON qk_members(uid,club);
CREATE TABLE qk_reports (
    id text PRIMARY KEY, seq bigint GENERATED ALWAYS AS IDENTITY, reporter text NOT NULL,
    subject text NOT NULL REFERENCES qk_users, at_ms bigint NOT NULL, report json NOT NULL
);
CREATE INDEX ON qk_reports(reporter,subject,at_ms);
CREATE TABLE qk_feedback (
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, sender text REFERENCES qk_users,
    message text NOT NULL, at_ms bigint NOT NULL
);
CREATE TABLE qk_rules (
    id text PRIMARY KEY, seq bigint GENERATED ALWAYS AS IDENTITY,
    owner text NOT NULL REFERENCES qk_users, name text NOT NULL, metadata json NOT NULL
);
CREATE INDEX ON qk_rules(owner);
CREATE TABLE qk_versions (
    id text PRIMARY KEY, publication text NOT NULL REFERENCES qk_rules ON DELETE CASCADE,
    version integer NOT NULL, source json NOT NULL
);
CREATE INDEX ON qk_versions(publication);

CREATE TABLE qk_events (
    id text PRIMARY KEY, seq bigint GENERATED ALWAYS AS IDENTITY, owner text NOT NULL REFERENCES qk_users,
    active boolean NOT NULL, event json NOT NULL
);
CREATE INDEX ON qk_events(owner) WHERE active;
CREATE TABLE qk_entries (event text REFERENCES qk_events,uid text REFERENCES qk_users,PRIMARY KEY(event,uid));
CREATE INDEX ON qk_entries(uid);
CREATE TABLE qk_fixtures (
    id text PRIMARY KEY, event text NOT NULL REFERENCES qk_events, position integer NOT NULL,
    room text NOT NULL, fixture json NOT NULL
);
CREATE INDEX ON qk_fixtures(event);
CREATE INDEX ON qk_fixtures(room) WHERE room <> '';

CREATE TABLE qk_sheets (
    id text PRIMARY KEY, seq bigint GENERATED ALWAYS AS IDENTITY, recorder text NOT NULL REFERENCES qk_users,
    offline boolean NOT NULL, sheet json NOT NULL
);
CREATE INDEX ON qk_sheets(recorder,seq);
CREATE INDEX ON qk_sheets(recorder,offline,md5(sheet->>'text'));
CREATE TABLE qk_parties (
    sheet text REFERENCES qk_sheets, uid text REFERENCES qk_users, decision text NOT NULL,
    PRIMARY KEY(sheet,uid)
);
CREATE INDEX ON qk_parties(uid,decision);
CREATE TABLE qk_puzzles (id text PRIMARY KEY,author text REFERENCES qk_users,puzzle json NOT NULL);
CREATE INDEX ON qk_puzzles(author);
CREATE TABLE qk_students (
    uid text PRIMARY KEY REFERENCES qk_users, rating integer NOT NULL, solved integer NOT NULL, progress json NOT NULL
);
CREATE INDEX ON qk_students(rating DESC,solved DESC);
CREATE TABLE qk_attempts (uid text PRIMARY KEY REFERENCES qk_users, attempt json NOT NULL);
CREATE TABLE qk_runs (uid text PRIMARY KEY REFERENCES qk_users, run json NOT NULL);
CREATE TABLE qk_scores (
    board text,uid text REFERENCES qk_users, time_ms bigint NOT NULL, steps bigint NOT NULL, at_ms bigint NOT NULL,
    PRIMARY KEY(board,uid)
);
CREATE INDEX ON qk_scores(board,time_ms,steps,at_ms);
CREATE INDEX ON qk_scores(uid);
