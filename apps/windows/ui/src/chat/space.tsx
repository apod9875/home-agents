import { Trash2 } from "lucide-react";
import { useRef, useState } from "react";
import { bridge, Failure } from "../bridge";
import { useChange, useFiles, useNotes, useTasks } from "../data";
import { useMe } from "../session";
import type { Chat, Note, SharedFile, Task, TaskStatus } from "../types";
import { Button, Confirm, Empty, Face, Field, IconButton, Loading, Problem, Sheet } from "../ui";
import { when } from "../words";
import { Files } from "./files";
import { Markdown } from "./markdown";

const STATUS: Record<TaskStatus, string> = { todo: "To do", doing: "Doing", done: "Done" };

export function SharedTasks({ chat }: { chat: Chat }) {
  const tasks = useTasks(chat.id);
  const [title, setTitle] = useState("");
  const [assignee, setAssignee] = useState("");
  const [open, setOpen] = useState<Task | null>(null);
  const refresh = [["chats", chat.id, "tasks"]];
  const add = useChange<void>(() => {
    const member = chat.members.find(({ id }) => id === assignee);
    return { method: "POST", path: ["chats", chat.id, "tasks"], body: { title, assignee: member ? { type: member.type, id: member.id } : null } };
  }, refresh);
  const move = useChange<{ task: Task; status: TaskStatus }>(({ task, status }) => ({
    method: "PATCH", path: ["chats", chat.id, "tasks", task.id], body: { version: task.version, status },
  }), refresh);
  if (!tasks.data) return tasks.error ? <Problem error={Failure.from(tasks.error)} /> : <Loading rows={3} />;
  return (
    <>
      <form className="add" onSubmit={(event) => { event.preventDefault(); add.mutate(undefined, { onSuccess: () => setTitle("") }); }}>
        <Field name="New task">{(id) => <input id={id} value={title} required maxLength={200} onChange={({ target }) => setTitle(target.value)} />}</Field>
        <Field name="For">
          {(id) => (
            <select id={id} value={assignee} onChange={({ target }) => setAssignee(target.value)}>
              <option value="">Anyone</option>
              {chat.members.map((member) => <option key={member.id} value={member.id}>{member.name}</option>)}
            </select>
          )}
        </Field>
        <Button type="submit" busy={add.isPending}>Add task</Button>
        <Problem error={add.error ?? move.error} />
      </form>
      {tasks.data.length === 0 && <Empty title="No tasks yet"><p>Agents in this chat can read, add and finish tasks too.</p></Empty>}
      <ul className="tasks">
        {tasks.data.map((task) => (
          <li key={task.id} className={task.status}>
            <button type="button" className="task-title" dir="auto" onClick={() => setOpen(task)}>{task.title}</button>
            <span className="task-line">
              <select aria-label={`Status of ${task.title}`} value={task.status} onChange={({ target }) => move.mutate({ task, status: target.value as TaskStatus })}>
                {Object.entries(STATUS).map(([status, name]) => <option key={status} value={status}>{name}</option>)}
              </select>
              {task.assignee && <><Face member={task.assignee} size="s" /><span dir="auto">{task.assignee.name}</span></>}
            </span>
          </li>
        ))}
      </ul>
      {open && <TaskSheet task={open} onClose={() => setOpen(null)} />}
    </>
  );
}

function TaskSheet({ task, onClose }: { task: Task; onClose: () => void }) {
  const path = ["chats", task.chatId, "tasks", task.id];
  const refresh = [["chats", task.chatId, "tasks"]];
  const [title, setTitle] = useState(task.title);
  const [details, setDetails] = useState(task.details);
  const save = useChange<void>(() => ({ method: "PATCH", path, body: { version: task.version, title, details } }), refresh);
  const remove = useChange<void>(() => ({ method: "DELETE", path }), refresh);
  const [asking, setAsking] = useState(false);
  if (asking) {
    return (
      <Confirm title="Delete this task?" action="Delete task" busy={remove.isPending} error={remove.error} onClose={() => setAsking(false)} onConfirm={() => remove.mutate(undefined, { onSuccess: onClose })}>
        It's deleted for everyone in this chat and can't be brought back.
      </Confirm>
    );
  }
  return (
    <Sheet title="Task" onClose={onClose}>
      <form onSubmit={(event) => { event.preventDefault(); save.mutate(undefined, { onSuccess: onClose }); }}>
        <Field name="Title">{(id) => <input id={id} value={title} required maxLength={200} onChange={({ target }) => setTitle(target.value)} />}</Field>
        <Field name="Details">{(id) => <textarea id={id} rows={5} value={details} onChange={({ target }) => setDetails(target.value)} />}</Field>
        <Problem error={save.error} />
        <footer>
          <Button look="danger" icon={Trash2} onClick={() => setAsking(true)}>Delete task</Button>
          <Button type="submit" look="main" busy={save.isPending}>Save</Button>
        </footer>
      </form>
    </Sheet>
  );
}

export function SharedNotes({ chat }: { chat: Chat }) {
  const notes = useNotes(chat.id);
  const [open, setOpen] = useState<Note | "new" | null>(null);
  if (!notes.data) return notes.error ? <Problem error={Failure.from(notes.error)} /> : <Loading rows={3} />;
  return (
    <>
      <Button onClick={() => setOpen("new")}>Add note</Button>
      {notes.data.length === 0 && <Empty title="No notes yet"><p>Keep what everyone here needs to know. Agents read notes too.</p></Empty>}
      <ul className="notes">
        {notes.data.map((note) => (
          <li key={note.id}>
            <button type="button" onClick={() => setOpen(note)}>
              <strong dir="auto">{note.title}</strong>
              <span dir="auto">{note.body.slice(0, 140) || note.url}</span>
              <small>{note.author.name}, {when(note.updatedAt)}</small>
            </button>
          </li>
        ))}
      </ul>
      {open && <NoteSheet chat={chat.id} note={open === "new" ? null : open} onClose={() => setOpen(null)} />}
    </>
  );
}

function NoteSheet({ chat, note, onClose }: { chat: string; note: Note | null; onClose: () => void }) {
  const [editing, setEditing] = useState(!note);
  const [title, setTitle] = useState(note?.title ?? "");
  const [body, setBody] = useState(note?.body ?? "");
  const [url, setUrl] = useState(note?.url ?? "");
  const refresh = [["chats", chat, "notes"]];
  const save = useChange<void>(() => ({
    method: note ? "PATCH" : "POST",
    path: ["chats", chat, "notes", ...(note ? [note.id] : [])],
    body: { version: note?.version, title, body, url: url.trim() || (note?.url ? "" : null) },
  }), refresh);
  const remove = useChange<void>(() => ({ method: "DELETE", path: ["chats", chat, "notes", note?.id ?? ""] }), refresh);
  const [asking, setAsking] = useState(false);
  if (asking) {
    return (
      <Confirm title="Delete this note?" action="Delete note" busy={remove.isPending} error={remove.error} onClose={() => setAsking(false)} onConfirm={() => remove.mutate(undefined, { onSuccess: onClose })}>
        It's deleted for everyone in this chat and can't be brought back.
      </Confirm>
    );
  }
  if (!editing && note) {
    return (
      <Sheet title={note.title} onClose={onClose} wide>
        <Markdown text={note.url ? `${note.body}\n\n<${note.url}>` : note.body} />
        <footer>
          <Button look="danger" icon={Trash2} onClick={() => setAsking(true)}>Delete note</Button>
          <Button look="main" onClick={() => setEditing(true)}>Edit</Button>
        </footer>
      </Sheet>
    );
  }
  return (
    <Sheet title={note ? "Edit note" : "New note"} onClose={onClose} wide>
      <form onSubmit={(event) => { event.preventDefault(); save.mutate(undefined, { onSuccess: onClose }); }}>
        <Field name="Title">{(id) => <input id={id} value={title} required maxLength={200} onChange={({ target }) => setTitle(target.value)} />}</Field>
        <Field name="Text">{(id) => <textarea id={id} rows={8} value={body} onChange={({ target }) => setBody(target.value)} />}</Field>
        <Field name="Link">{(id) => <input id={id} type="url" value={url} placeholder="https://" onChange={({ target }) => setUrl(target.value)} />}</Field>
        <Problem error={save.error} />
        <footer>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" look="main" busy={save.isPending}>Save note</Button>
        </footer>
      </form>
    </Sheet>
  );
}

export function SharedFiles({ chat }: { chat: Chat }) {
  const me = useMe();
  const files = useFiles(chat.id);
  const picker = useRef<HTMLInputElement>(null);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [busy, setBusy] = useState(false);
  const refresh = [["chats", chat.id, "files"]];
  const add = useChange<string>((uploadId) => ({ method: "POST", path: ["chats", chat.id, "files"], body: { uploadId } }), refresh);
  const remove = useChange<string>((id) => ({ method: "DELETE", path: ["chats", chat.id, "files", id] }), refresh);
  const [removing, setRemoving] = useState<SharedFile | null>(null);
  const upload = async (chosen: File[]) => {
    setBusy(true);
    setFailure(null);
    try {
      for (const file of chosen) await add.mutateAsync((await bridge.upload(file)).id);
    } catch (error) {
      setFailure(Failure.from(error));
    }
    setBusy(false);
  };
  if (!files.data) return files.error ? <Problem error={Failure.from(files.error)} /> : <Loading rows={3} />;
  return (
    <>
      <Button busy={busy} onClick={() => picker.current?.click()}>{busy ? "Uploading" : "Add files"}</Button>
      <input ref={picker} type="file" multiple hidden onChange={(event) => {
        void upload([...(event.target.files ?? [])]);
        event.target.value = "";
      }} />
      <Problem error={failure} />
      {files.data.length === 0 && <Empty title="No files yet"><p>Files sent in messages show up here as well.</p></Empty>}
      <ul className="shared-files">
        {files.data.map((file) => (
          <li key={file.id}>
            <Files files={[file]} />
            <small>{file.sender.name}, {when(file.createdAt)}</small>
            {(file.sender.id === me || chat.ownerId === me) && (
              <IconButton name={`Delete ${file.name}`} icon={Trash2} onClick={() => setRemoving(file)} />
            )}
          </li>
        ))}
      </ul>
      {removing && (
        <Confirm title={`Delete “${removing.name}”?`} action="Delete file" busy={remove.isPending} error={remove.error} onClose={() => setRemoving(null)} onConfirm={() => remove.mutate(removing.id, { onSuccess: () => setRemoving(null) })}>
          It's deleted for everyone in this chat, also from the message it was sent with. It can't be brought back.
        </Confirm>
      )}
    </>
  );
}
