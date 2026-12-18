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
), extra AS (
    SELECT number,prime,kind FROM qk_encounters WHERE uid=$1 AND at_ms >= $7
      AND (($8 AND kind='offline') OR ($9 AND kind='import'))
), freq AS (
    SELECT category,number,count(*) AS n FROM (
        SELECT CASE WHEN penalty THEN 2 WHEN prime THEN 0 ELSE 1 END category,number
        FROM hands WHERE number<>'X' AND (penalty OR number NOT IN ('0','1'))
        UNION ALL
        SELECT CASE WHEN prime THEN 0 ELSE 1 END,number FROM extra WHERE number NOT IN ('0','1')
    ) f GROUP BY category,number
), tactics AS (
    SELECT size,json_build_array(count(*) FILTER (WHERE good),count(*) FILTER (WHERE good AND won),sum(n),sum(bad)) AS stats
    FROM (SELECT room,actor,size,won,bool_or(NOT penalty) AS good,count(*) AS n,count(*) FILTER(WHERE penalty) AS bad
        FROM hands GROUP BY room,actor,size,won) t GROUP BY size
), strategy AS (
    SELECT kind,json_build_array(count(*),count(*) FILTER(WHERE won),sum(n)) AS stats FROM (
        SELECT room,actor,won,kind,count(*) AS n FROM hands
        CROSS JOIN LATERAL (VALUES ('cut57',cut),('revolution',revolution),('joker',used_joker OR strpos(cards,'X')>0),
            ('factors',factors),('afterDraw',after_draw),('out',went_out),('long',size>=5),
            ('faces',size>=2 AND cards ~ '^[TJQK]+$')) AS x(kind,used)
        WHERE NOT penalty AND used GROUP BY room,actor,won,kind
    ) s GROUP BY kind
)
SELECT json_build_object(
    'games',count(*),'wins',count(*) FILTER(WHERE won),
    'lists', (SELECT json_agg(ARRAY(SELECT json_build_array(number,n) FROM freq WHERE category=i
        ORDER BY n DESC,length(number),number COLLATE "C" LIMIT 30) ORDER BY i) FROM generate_series(0,2) i),
    'tactic',coalesce((SELECT json_object_agg(size,stats) FROM tactics),'{}'),
    'strategy',coalesce((SELECT json_object_agg(kind,stats) FROM strategy),'{}'),
    'supplemental',(SELECT json_build_array(count(*) FILTER(WHERE kind='offline'),count(*) FILTER(WHERE kind='import')) FROM extra)
) FROM matches
