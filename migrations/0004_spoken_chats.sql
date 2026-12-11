-- 4: voice chats, listed apart from text chats.
ALTER TABLE conversations ADD COLUMN spoken INTEGER NOT NULL DEFAULT 0;
