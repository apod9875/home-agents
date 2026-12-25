import { Check, Hourglass, type LucideIcon, Play } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import type { Ticket, TicketStatus } from "../types";
import { Face, Sheet, useNow } from "../ui";
import { ago, time } from "../words";

const ZONES: { status: TicketStatus; name: string; icon: LucideIcon }[] = [
  { status: "waiting", name: "Waiting", icon: Hourglass },
  { status: "working", name: "Working", icon: Play },
  { status: "done", name: "Done", icon: Check },
];
const TICKET_WIDTH = 184;
const GAP = 8;

/** Work moves one way along the rail: waiting, working, done. */
export function Rail({ tickets, hint, onShow }: { tickets: Ticket[]; hint: string; onShow: (messageId: string) => void }) {
  const row = useRef<HTMLOListElement>(null);
  const [room, setRoom] = useState(4);
  const [listing, setListing] = useState(false);
  const places = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    const element = row.current;
    if (!element) return;
    const measure = () => setRoom(Math.max(1, Math.floor((element.clientWidth + GAP) / (TICKET_WIDTH + GAP))));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  // Whole tickets only. Finished work gives up its place first.
  const kept = new Set([...tickets].sort((a, b) => Number(a.status === "done") - Number(b.status === "done")).slice(0, room));
  const inOrder = ZONES.flatMap((zone) => tickets.filter((ticket) => ticket.status === zone.status));
  const shown = inOrder.filter((ticket) => kept.has(ticket));
  const hidden = tickets.length - shown.length;

  // A ticket slides to its new place when its status changes. Places are measured from the
  // start edge, so a mirrored rail stays still when the window or the details change its width.
  useLayoutEffect(() => {
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const mirrored = row.current !== null && getComputedStyle(row.current).direction === "rtl";
    const next = new Map<string, number>();
    for (const element of row.current?.querySelectorAll<HTMLElement>("[data-agent]") ?? []) {
      const id = element.dataset.agent ?? "";
      const end = (element.offsetParent?.clientWidth ?? 0) - element.offsetLeft - element.offsetWidth;
      const place = mirrored ? end : element.offsetLeft;
      next.set(id, place);
      const before = places.current.get(id);
      if (still || !element.animate) continue;
      if (before === undefined) {
        element.animate([{ opacity: 0, translate: "0 -10px" }, { opacity: 1, translate: "0 0" }], { duration: 200, easing: "ease-out" });
      } else if (before !== place) {
        element.animate([{ translate: `${mirrored ? place - before : before - place}px 0` }, { translate: "0 0" }], { duration: 240, easing: "cubic-bezier(.2,.8,.2,1)" });
      }
    }
    places.current = next;
  });

  return (
    <section className="rail" aria-label="Who has the work">
      <div className="rail-bar glass" aria-hidden="true" />
      {tickets.length === 0 && <p className="rail-hint">{hint}</p>}
      <ol ref={row}>
        {shown.map((ticket) => (
          <li key={ticket.agent.id} data-agent={ticket.agent.id}><Slip ticket={ticket} onShow={onShow} /></li>
        ))}
      </ol>
      {hidden > 0 && <button type="button" className="rail-more" aria-haspopup="dialog" onClick={() => setListing(true)}>{hidden} more</button>}
      {listing && (
        <Sheet title="Who has the work" onClose={() => setListing(false)}>
          <ul className="slips">
            {inOrder.map((ticket) => (
              <li key={ticket.agent.id}><Slip ticket={ticket} onShow={(messageId) => {
                setListing(false);
                // The message can only take the focus once the sheet is gone.
                requestAnimationFrame(() => onShow(messageId));
              }} /></li>
            ))}
          </ul>
        </Sheet>
      )}
    </section>
  );
}

function Slip({ ticket, onShow }: { ticket: Ticket; onShow: (messageId: string) => void }) {
  const now = useNow();
  const zone = ZONES.find(({ status }) => status === ticket.status);
  const Icon = zone?.icon ?? Hourglass;
  return (
    <button type="button" className={`ticket ${ticket.status}`} onClick={() => onShow(ticket.answerId ?? ticket.messageId)}>
      <Face member={ticket.agent} size="s" />
      <span className="ticket-name" dir="auto">{ticket.agent.name}</span>
      <span className="ticket-status">
        <Icon aria-hidden="true" />
        {zone?.name}
        <time>{ticket.answeredAt ? time(ticket.answeredAt) : ago(ticket.readAt ?? ticket.askedAt, now)}</time>
      </span>
      <span className="ticket-text" dir="auto">{ticket.text || "A file"}</span>
    </button>
  );
}
