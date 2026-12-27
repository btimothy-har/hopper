-- The tickets that exist when the dot comes start as read: each one's read point moves to its newest post. A read
-- point is never moved back, so a ticket that the person has read further stays where it is.
UPDATE conversations
SET read_through = (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = conversations.id)
WHERE ticket_id IS NOT NULL
  AND (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = conversations.id) > read_through;
