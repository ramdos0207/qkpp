-- Select only visible cursors. The shared projection rechecks the actor
-- filter after anonymizing participants and verifies the full move search.
WITH allowed AS NOT MATERIALIZED (
    SELECT m.*,r.turn_summary,
        CASE WHEN $5='turns' THEN coalesce((turn_summary->>'turns')::bigint,0) ELSE 0 END AS turns,
        CASE WHEN $5='old' THEN -seq ELSE seq END AS position
    FROM qk_matches m JOIN qk_rooms r ON r.id=m.room
    WHERE ($1 AND r.access='public' AND r.finished)
        OR (NOT $1 AND m.finished_ms>=$3 AND EXISTS (
            SELECT 1 FROM qk_results p WHERE p.actor=$2 AND p.room=m.room
        ) AND ($4 OR m.ranked OR ($6 AND r.access='public')))
)
SELECT room FROM allowed
WHERE ($7='' OR (turns,position) < (SELECT turns,position FROM allowed WHERE room=$7))
    AND ($8::bigint IS NULL OR (turn_summary #>> '{fields,0,cards}')::bigint=$8)
    AND ($9='' OR preset=$9) AND ($10=0 OR people=$10)
    AND (NOT $11 OR ranked) AND (NOT $12 OR NOT ranked)
    AND ($13='' OR has_bot=($13='bot'))
    AND ($14='' OR official=($14='official'))
    AND ($15::bigint IS NULL OR finished_ms>=$15)
    AND ($16::bigint IS NULL OR finished_ms<$16)
    AND (NOT $17 OR EXISTS (
        SELECT 1 FROM qk_hands h WHERE h.room=allowed.room AND (NOT $18 OR h.actor=$2)
        AND ($19=0 OR octet_length(h.cards)=$19)
    ))
    AND ($20::text[] IS NULL OR EXISTS (
        SELECT 1 FROM qk_results p WHERE p.room=allowed.room AND p.actor=ANY($20)
    ))
ORDER BY turns DESC, position DESC LIMIT $21::integer
