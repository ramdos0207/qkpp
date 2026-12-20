, extra AS (
    SELECT number,prime,kind FROM qk_encounters WHERE uid=$1 AND at_ms >= $7
      AND (($8 AND kind='offline') OR ($9 AND kind='import'))
), freq AS (
    SELECT category,number,count(*) AS n FROM (
        SELECT CASE WHEN penalty THEN 2 WHEN prime THEN 0 ELSE 1 END category,number
        FROM hands WHERE number<>'X' AND (penalty OR number NOT IN ('0','1'))
        UNION ALL
        SELECT CASE WHEN prime THEN 0 ELSE 1 END,number FROM extra WHERE number NOT IN ('0','1')
    ) f GROUP BY category,number
), leads AS (
    SELECT (field_play->>'starter')::boolean AS starter, (field_play->>'opening')::boolean AS opening,
        (field_play->>'firstCards')::int AS "firstCards", size, field_play->>'outcome' AS outcome,
        count(*) AS count, count(*) FILTER(WHERE won) AS wins
    FROM hands WHERE field_play->>'outcome' IS NOT NULL GROUP BY 1,2,3,4,5
), reply_sizes AS (
    SELECT size, CASE WHEN number='X' THEN 0 ELSE length(number) END AS digits,
        count(*) AS count, count(*) FILTER(WHERE (field_play->>'answered')::boolean) AS answered
    FROM hands WHERE field_play->>'answered' IS NOT NULL GROUP BY 1,2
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
    'leads',coalesce((SELECT json_agg(l ORDER BY starter,opening,"firstCards",size,outcome COLLATE "C") FROM leads l),'[]'),
    'replySizes',coalesce((SELECT json_agg(s ORDER BY size,digits) FROM reply_sizes s),'[]'),
    'tactic',coalesce((SELECT json_object_agg(size,stats) FROM tactics),'{}'),
    'strategy',coalesce((SELECT json_object_agg(kind,stats) FROM strategy),'{}'),
    'supplemental',(SELECT json_build_array(count(*) FILTER(WHERE kind='offline'),count(*) FILTER(WHERE kind='import')) FROM extra)
) FROM matches
