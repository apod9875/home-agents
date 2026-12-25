-- When the agent first received the message in its inbox.
ALTER TABLE deliveries ADD COLUMN read_at INTEGER;
CREATE INDEX deliveries_message ON deliveries(message_seq);
