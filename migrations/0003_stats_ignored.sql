-- Game accounts that the daily statistics leave out: the operator's own test
-- accounts, so that the public charts count other people using the server.
--
-- A website user covers every game account linked to it, including accounts
-- made later. A PID covers one account that is not linked to a website user.
-- The live numbers are not filtered; these only affect the daily charts.

CREATE TABLE stats_ignored_users (
    user_id bigint PRIMARY KEY
);

CREATE TABLE stats_ignored_pids (
    pid integer PRIMARY KEY
);

-- The new-accounts count looks accounts up by the day they were created.
CREATE INDEX accounts_created_at ON accounts (created_at);
