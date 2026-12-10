-- Forma classroom storage. Optional: the app runs without it.
-- A frozen scene is stored once and read by whoever holds its link.
-- Live traffic (answers, polls) goes over Realtime broadcast and is not stored.

create table if not exists public.scenes (
  id uuid primary key default gen_random_uuid(),
  room text not null,
  title text not null default '',
  graph jsonb not null,
  author uuid not null default auth.uid(),
  created_at timestamptz not null default now(),
  constraint scenes_room_len check (char_length(room) between 6 and 64),
  constraint scenes_title_len check (char_length(title) <= 200),
  -- A scene graph is small. Refuse anything that is not.
  constraint scenes_graph_size check (pg_column_size(graph) < 262144)
);

create index if not exists scenes_room_idx on public.scenes (room);
create index if not exists scenes_author_idx on public.scenes (author);

alter table public.scenes enable row level security;

-- Nobody can list or browse scenes. Visitors without a session have no
-- access to the table at all; a session sees only the rows it published.
revoke all on table public.scenes from anon;
revoke all on table public.scenes from authenticated;
grant select, insert, delete on table public.scenes to authenticated;

create policy "a session reads its own scenes" on public.scenes
  for select to authenticated using (author = (select auth.uid()));

-- Only a signed-in session (anonymous sign-in counts) may publish, and only as itself.
create policy "a session publishes its own scenes" on public.scenes
  for insert to authenticated with check (author = (select auth.uid()));

create policy "a session deletes its own scenes" on public.scenes
  for delete to authenticated using (author = (select auth.uid()));

-- Reading by link goes through this one function. It returns the graph of
-- exactly one scene, chosen by its unguessable id, and nothing else: no
-- listing, no room code, no author.
create or replace function public.get_scene(p_id uuid)
returns jsonb
language sql
stable
security definer
set search_path = ''
as $$
  select s.graph from public.scenes s where s.id = p_id
$$;

revoke all on function public.get_scene(uuid) from public;
grant execute on function public.get_scene(uuid) to anon, authenticated;
