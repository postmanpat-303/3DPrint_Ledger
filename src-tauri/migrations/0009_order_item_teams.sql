ALTER TABLE order_items ADD COLUMN teams TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(teams) AND json_type(teams) = 'object');
