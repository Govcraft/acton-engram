-- Lists the turns of a recorded chat as one JSON array, in order.
--
-- "answer" is null if the model gave none. "recorded" is what the memory brought
-- back at the time, to compare with. A turn that the memory never finished, such
-- as when the engine stopped in the middle, changed nothing and is left out.
WITH
  recalled AS MATERIALIZED (
    SELECT payload_json ->> 'turn' AS turn, payload_json ->> 'remembered' AS remembered,
           payload_json -> 'history' = '[]' AS opens
    FROM events WHERE message_type = 'memory.recalled'),
  answered AS MATERIALIZED (
    SELECT payload_json ->> 'turn' AS turn, payload_json ->> 'text' AS text
    FROM events WHERE message_type = 'chat.answered'),
  learned AS MATERIALIZED (
    SELECT payload_json ->> 'turn' AS turn
    FROM events WHERE message_type = 'memory.learned'),
  turns AS (
    SELECT said.rowid AS place,
      json_object(
        -- After a restart the model can't read the chat so far, even if its name
        -- is the same. The number makes the replay begin a new chat there too.
        'chat', said.payload_json ->> 'chat' || '#' || sum(opens) OVER (ORDER BY said.rowid),
        'turn', turn,
        'at', said.payload_json -> 'at',
        'text', said.payload_json ->> 'text',
        'answer', answered.text,
        'recorded', remembered) AS item
    FROM events AS said
    JOIN learned ON learned.turn = said.payload_json ->> 'turn'
    JOIN recalled USING (turn)
    LEFT JOIN answered USING (turn)
    WHERE said.message_type = 'chat.said')
SELECT json_group_array(json(item)) FROM (SELECT item FROM turns ORDER BY place);
