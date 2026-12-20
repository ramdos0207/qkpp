, replies AS (
    SELECT cards,number,count(*) AS count,
        count(*) FILTER(WHERE (field_play->>'answered')::boolean) AS answered
    FROM hands WHERE size=$7 AND field_play->>'answered' IS NOT NULL
        AND ($8='' OR cards=$8 OR number=$8)
    GROUP BY cards,number
)
SELECT json_build_object(
    'total', (SELECT count(*) FROM replies),
    'rows', coalesce((SELECT json_agg(r) FROM (
        SELECT * FROM replies
        ORDER BY CASE WHEN NOT $9 THEN count END DESC, (number='X') DESC,
            length(number) DESC, number COLLATE "C" DESC, cards COLLATE "C"
        LIMIT 30 OFFSET $10::integer
    ) r),'[]')
)
