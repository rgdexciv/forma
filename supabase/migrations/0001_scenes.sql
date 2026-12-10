-- Forma classroom storage. Optional: the app runs without it.
-- A frozen scene is stored once and read by everyone who opens its link.
-- Live traffic (answers, polls) goes over Realtime broadcast and is not stored.

create table if not exists public.scenes (
  id uuid primary key default gen_random_uuid(),
  room text not null,
  title text not null default '',
  graph jsonb not null,
  author uuid not null default auth.uid(),
  created_at timestamptz not null default now(),
  -- A scene graph is small. Refuse anything that is not.
  constraint scenes_graph_size check (pg_column_size(graph) < 262144)
);

create index if not exists scenes_room_idx on public.scenes (room);

alter table public.scenes enable row level security;

-- Anyone holding the link (the id is an unguessable uuid) may read the scene.
create policy "scenes are readable by link" on public.scenes
  for select to anon, authenticated using (true);

-- Only a signed-in session (anonymous sign-in counts) may publish, and only as itself.
create policy "a session publishes its own scenes" on public.scenes
  for insert to authenticated with check (author = auth.uid());

create policy "a session deletes its own scenes" on public.scenes
  for delete to authenticated using (author = auth.uid());
