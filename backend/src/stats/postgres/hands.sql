-- Count tactics once per actor and game, frequencies once per declaration.
WITH matches AS (
    SELECT m.room,coalesce(r.won,false) AS won
    FROM qk_matches m LEFT JOIN qk_results r ON r.room=m.room AND r.actor=$1
    WHERE ($2 OR r.actor IS NOT NULL) AND m.finished_ms >= $6
      AND ($3='' OR preset=$3) AND ($4=0 OR people=$4)
      AND CASE $5::text WHEN 'human' THEN NOT has_bot WHEN 'bot' THEN has_bot
            WHEN 'rated' THEN ranked WHEN 'casual' THEN NOT ranked ELSE true END
), hands AS (
    SELECT h.*,r.won,octet_length(cards) AS size
    FROM matches m JOIN qk_hands h USING(room) JOIN qk_results r ON r.room=h.room AND r.actor=h.actor
    WHERE ($2 OR h.actor=$1) AND h.actor NOT LIKE 'bot:%'
)
