// The parts every screen shares.

import { Check, ChevronDown, ChevronRight, Copy, type LucideIcon, X } from "lucide-react";
import { type ComponentProps, type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { Failure } from "./bridge";
import type { MemberType } from "./types";
import { initials, label } from "./words";

/** People are circles and agents are square tiles, so they never look the same. */
export function Face({ member, size = "m" }: { member: { type: MemberType; id: string; name: string }; size?: "xs" | "s" | "m" | "l" }) {
  const letters = initials(member.name);
  return (
    <span className={`face ${member.type} ${size}`} data-label={label(member.id)} aria-hidden="true">
      {size === "xs" ? [...letters][0] : letters}
    </span>
  );
}

/** The others in a chat: one face, or up to three small ones. */
export function Faces({ members }: { members: ComponentProps<typeof Face>["member"][] }) {
  const shown = members.slice(0, 3);
  return <span className="faces">{shown.map((member) => <Face key={member.id} member={member} size={shown.length > 1 ? "xs" : "m"} />)}</span>;
}

type ButtonProps = ComponentProps<"button"> & { look?: "main" | "plain" | "quiet" | "danger"; icon?: LucideIcon; busy?: boolean };

export function Button({ look = "plain", icon: Icon, busy, children, className = "", disabled, ...rest }: ButtonProps) {
  return (
    <button type="button" className={`button ${look} ${className}`} disabled={disabled || busy} aria-busy={busy} {...rest}>
      {Icon && <Icon aria-hidden="true" />}
      {children}
    </button>
  );
}

/** A button with only an icon. Its name shows as a tip and is read aloud. */
export function IconButton({ name, icon: Icon, className = "", ...rest }: ComponentProps<"button"> & { name: string; icon: LucideIcon }) {
  return (
    <button type="button" className={`icon-button ${className}`} aria-label={name} title={name} {...rest}>
      <Icon aria-hidden="true" />
    </button>
  );
}

export function Problem({ error, children }: { error: Failure | null | undefined; children?: ReactNode }) {
  if (!error) return null;
  return (
    <p className="problem" role="alert">
      {error.message} {children}
    </p>
  );
}

export function Field({ name, hint, children }: { name: string; hint?: string; children: (id: string, hintId?: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{name}</label>
      {children(id, hint ? `${id}-hint` : undefined)}
      {hint && <p id={`${id}-hint`} className="hint">{hint}</p>}
    </div>
  );
}

export function Select(props: ComponentProps<"select">) {
  return <span className="select"><select {...props} /><ChevronDown aria-hidden="true" /></span>;
}

/** A part that stays closed until it's wanted. */
export function More({ title, note, open, children }: { title: string; note?: string; open?: boolean; children: ReactNode }) {
  return (
    <details className="more" open={open || undefined}>
      <summary><ChevronRight aria-hidden="true" /> {title} {note && <small>{note}</small>}</summary>
      {children}
    </details>
  );
}

export function Sheet({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className={`sheet ${wide ? "wide" : ""}`}
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => event.target === dialog.current && onClose()}
    >
      <div className="sheet-body">
        <header>
          <h2 id={id}>{title}</h2>
          <IconButton name="Close" icon={X} onClick={onClose} />
        </header>
        {children}
      </div>
    </dialog>
  );
}

/** Ask before something that can't be undone. */
export function Confirm({ title, children, action, busy, error, onConfirm, onClose }: {
  title: string; children: ReactNode; action: string; busy?: boolean; error?: Failure | null;
  onConfirm: () => void; onClose: () => void;
}) {
  return (
    <Sheet title={title} onClose={onClose}>
      <p>{children}</p>
      <Problem error={error} />
      <footer>
        <Button onClick={onClose}>Cancel</Button>
        <Button look="danger" busy={busy} onClick={onConfirm}>{action}</Button>
      </footer>
    </Sheet>
  );
}

export function CopyButton({ text, children = "Copy", look = "plain" }: { text: string; children?: string; look?: "main" | "plain" | "quiet" }) {
  const [copied, setCopied] = useState<boolean | null>(null);
  useEffect(() => {
    if (copied === null) return;
    const timer = window.setTimeout(() => setCopied(null), 2500);
    return () => window.clearTimeout(timer);
  }, [copied]);
  const copy = () => navigator.clipboard.writeText(text).then(() => setCopied(true), () => setCopied(false));
  return (
    <Button look={look} icon={copied ? Check : Copy} onClick={() => void copy()}>
      <span aria-live="polite">{copied === null ? children : copied ? "Copied" : "Select it and copy"}</span>
    </Button>
  );
}

export function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <h2>{title}</h2>
      {children}
    </div>
  );
}

/** Placeholder rows with the shape of what is loading. */
export function Loading({ rows = 4 }: { rows?: number }) {
  return (
    <div className="loading" role="status" aria-label="Loading">
      {Array.from({ length: rows }, (_, row) => <span key={row} />)}
    </div>
  );
}

export function useNow(everyMs = 30_000): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), everyMs);
    return () => window.clearInterval(timer);
  }, [everyMs]);
  return now;
}
