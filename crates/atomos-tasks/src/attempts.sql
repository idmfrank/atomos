-- Only installed in a fresh synthetic accounting store.
CREATE TABLE attempt (
 id INTEGER PRIMARY KEY CHECK(id>0),
 task_id INTEGER NOT NULL REFERENCES task(id),
 input_cap INTEGER NOT NULL CHECK(input_cap>0),
 output_cap INTEGER NOT NULL CHECK(output_cap>0),
 tool_cap INTEGER NOT NULL CHECK(tool_cap>=0),
 reserved INTEGER NOT NULL CHECK(reserved>0),
 phase TEXT NOT NULL CHECK(phase IN
   ('reserved','void','unknown','settled','delivered','suppressed','overrun')),
 actual INTEGER CHECK(actual>0),
 CHECK((actual IS NULL) = (phase IN ('reserved','void','unknown')))
) STRICT;
CREATE UNIQUE INDEX one_attempt_pending ON attempt((1))
 WHERE phase IN ('reserved','unknown','settled');
CREATE INDEX counted_attempts ON attempt(task_id) WHERE phase!='void';

-- Part of the same commit as cancellation, failure or crash recovery.
-- A send marker is never reversed. Known charges survive suppressed delivery.
CREATE TRIGGER close_attempt AFTER UPDATE OF state ON task
 WHEN OLD.state='running' AND NEW.state!='running'
BEGIN
 UPDATE attempt SET phase=CASE phase WHEN 'reserved' THEN 'void' ELSE 'suppressed' END
 WHERE task_id=NEW.id AND phase IN ('reserved','settled');
END;
