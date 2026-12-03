-- The game server's own database. The website never writes these tables
-- directly; it goes through the game server's API (docs/game-web-split.md).
--
-- The website user ID in `accounts.user_id` is a plain number: there is no
-- foreign key across databases. The API checks ownership when a user acts on
-- an account.

CREATE TABLE accounts (
    pid integer PRIMARY KEY,
    username text NOT NULL,
    -- The key derived from the game password, 16 bytes.
    kerberos_key bytea NOT NULL CHECK (octet_length(kerberos_key) = 16),
    -- The website account that owns this game account, if any.
    user_id bigint,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Names differing only in case are the same account.
CREATE UNIQUE INDEX accounts_username_lower ON accounts (lower(username));
CREATE INDEX accounts_user_id ON accounts (user_id);

-- Player IDs, handed out by the game server and the API.
CREATE SEQUENCE account_pid AS integer START 1000;

-- What the game server keeps across a restart: one row, written when it stops
-- and taken when it starts.
CREATE TABLE server_state (
    id integer PRIMARY KEY,
    data bytea NOT NULL,
    saved_at timestamptz NOT NULL DEFAULT now()
);

-- Who has removed whom from their friends in the game. Everybody is otherwise
-- a friend, so only these exceptions are stored.
CREATE TABLE blocks (
    pid integer NOT NULL,
    blocked_pid integer NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (pid, blocked_pid)
);

-- What the game server records for the statistics page. `daily_players` is only
-- there to count each player once a day, and is kept for 30 days.
CREATE TABLE server_now (
    id integer PRIMARY KEY CHECK (id = 1),
    players integer NOT NULL,
    lobbies integer NOT NULL,
    lobby_players integer NOT NULL
);

CREATE TABLE daily_stats (
    day date PRIMARY KEY,
    peak_players integer NOT NULL DEFAULT 0,
    lobbies integer NOT NULL DEFAULT 0,
    sign_ins integer NOT NULL DEFAULT 0
);

CREATE TABLE daily_players (
    day date NOT NULL,
    pid integer NOT NULL,
    PRIMARY KEY (day, pid)
);
