, freq AS (
    SELECT CASE WHEN penalty THEN 2 WHEN prime THEN 0 ELSE 1 END AS category,number,count(*) AS n
    FROM hands WHERE number<>'X' AND (penalty OR number NOT IN ('0','1'))
    GROUP BY 1,number
), leads AS (
    SELECT (field_play->>'starter')::boolean AS starter, (field_play->>'opening')::boolean AS opening,
        (field_play->>'firstCards')::int AS "firstCards", size, field_play->>'outcome' AS outcome,
        count(*) AS count, count(*) FILTER(WHERE won) AS wins
    FROM hands WHERE field_play->>'outcome' IS NOT NULL GROUP BY 1,2,3,4,5
), reply_sizes AS (
    SELECT size, CASE WHEN number='X' THEN 0 ELSE length(number) END AS digits,
        count(*) AS count, count(*) FILTER(WHERE (field_play->>'answered')::boolean) AS answered
    FROM hands WHERE field_play->>'answered' IS NOT NULL GROUP BY 1,2
)
SELECT json_build_object(
    'games',count(*),'wins',count(*) FILTER(WHERE won),
    'lists', (SELECT json_agg(ARRAY(SELECT json_build_array(number,n) FROM freq WHERE category=i
        ORDER BY n DESC,length(number),number COLLATE "C" LIMIT 30) ORDER BY i) FROM generate_series(0,2) i),
    'leads',coalesce((SELECT json_agg(l ORDER BY starter,opening,"firstCards",size,outcome COLLATE "C") FROM leads l),'[]'),
    'replySizes',coalesce((SELECT json_agg(s ORDER BY size,digits) FROM reply_sizes s),'[]')
) FROM matches
