CREATE TABLE IF NOT EXISTS passports (
 project TEXT PRIMARY KEY, epoch BLOB NOT NULL DEFAULT (randomblob(16)),
 revision INTEGER NOT NULL DEFAULT 1, data TEXT NOT NULL, archived INTEGER NOT NULL DEFAULT 0,
 updated INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE IF NOT EXISTS passport_memory (
 id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT NOT NULL REFERENCES passports(project) ON DELETE CASCADE,
 category TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, tags TEXT NOT NULL,
 source TEXT NOT NULL, digest TEXT NOT NULL, state TEXT NOT NULL, sensitivity TEXT NOT NULL,
 share INTEGER NOT NULL, pinned INTEGER NOT NULL, created INTEGER NOT NULL DEFAULT (unixepoch()),
 updated INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX IF NOT EXISTS passport_memory_project ON passport_memory(project, updated DESC, id DESC);
CREATE VIRTUAL TABLE IF NOT EXISTS passport_search USING fts5(title, body, tags);
CREATE TRIGGER IF NOT EXISTS passport_insert AFTER INSERT ON passport_memory BEGIN
 INSERT INTO passport_search(rowid,title,body,tags) VALUES(new.id,new.title,new.body,new.tags);
END;
CREATE TRIGGER IF NOT EXISTS passport_delete AFTER DELETE ON passport_memory BEGIN
 DELETE FROM passport_search WHERE rowid=old.id;
END;
CREATE TRIGGER IF NOT EXISTS passport_update AFTER UPDATE OF title,body,tags ON passport_memory BEGIN
 DELETE FROM passport_search WHERE rowid=old.id;
 INSERT INTO passport_search(rowid,title,body,tags) VALUES(new.id,new.title,new.body,new.tags);
END;
CREATE TABLE IF NOT EXISTS passport_presets (
 project TEXT NOT NULL REFERENCES passports(project) ON DELETE CASCADE,
 name TEXT NOT NULL, spec TEXT NOT NULL, PRIMARY KEY(project, name)
);
CREATE TABLE IF NOT EXISTS scheduler_passport (
 job INTEGER PRIMARY KEY REFERENCES scheduler_jobs(id) ON DELETE CASCADE,
 project TEXT NOT NULL, stamp TEXT NOT NULL, hash TEXT NOT NULL, body TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS passport_invalidate_update AFTER UPDATE OF revision ON passports BEGIN
 UPDATE scheduler_passport SET body='' WHERE project=new.project;
END;
CREATE TRIGGER IF NOT EXISTS passport_invalidate_delete AFTER DELETE ON passports BEGIN
 UPDATE scheduler_passport SET body='' WHERE project=old.project;
END;
