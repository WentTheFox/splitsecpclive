-- What the statistics page shows for each mode: the players in public and in
-- private lobbies. The order of the modes is race, elimination, survival.
ALTER TABLE server_now
    ADD COLUMN race_public integer NOT NULL DEFAULT 0,
    ADD COLUMN race_private integer NOT NULL DEFAULT 0,
    ADD COLUMN elimination_public integer NOT NULL DEFAULT 0,
    ADD COLUMN elimination_private integer NOT NULL DEFAULT 0,
    ADD COLUMN survival_public integer NOT NULL DEFAULT 0,
    ADD COLUMN survival_private integer NOT NULL DEFAULT 0;
