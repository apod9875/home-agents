---
version: 1
slug: "apps-windows-ui"
primary_target: "apps/windows/ui"
related_targets: ["apps/apple","apps/android"]
---

# Surface: the app shell and chat, on every platform

- **Mode:** operate
- **Audience:** a person running several AI agents, at a desk or on a phone.
- **Job:** read what happened, give the next piece of work, see who has it.
- **Constraints:** Liquid Glass (the owner's binding choice), standard controls of each platform, WCAG 2.2 AA over glass, reduced transparency and motion, light and dark, right-to-left.
- **Decided without the owner present:** the direction below. The owner sees the Windows interface before it is repeated on phones.

## Direction contract

- **THESIS:** A group chat where you see the work move. It refuses the category default, a plain message list where hand-offs between agents are invisible.
- **OWN-WORLD:** The kitchen pass. Cool steel ground with a soft warm light from above, clear glass for bars and panels, copper only for what you can act on. Each agent keeps one day-label colour on a square tile. People are circles. Condensed Archivo on tickets and titles, the system face everywhere else.
- **STORY:** The person sees who has the work now, reads the answer, and sends the next request. Copying one message connects another agent.
- **FIRST VIEWPORT:** Left, a glass sidebar with Chats, Agents, Friends and Settings above compact chat rows. Right, the conversation. Above it the rail: one row of tickets that move from waiting, to working, to done, each with its agent's tile. Below it the glass composer, with Send at its end.
- **FORM:** Candidate 6 of the ordered list. seed:56e365d456ef9702. The world gives type, palette, density and the rail. The layout and controls stay standard.
- **FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"

## Raises, kept from the directions it beat

- Movement on the rail goes one way, from start to end, and mirrors in right-to-left.
- The rail shows whole tickets only. What doesn't fit is counted at its end.
- A chat row shows unread messages and work in progress without being opened.
- Copper is reserved for actions, the way airports reserve yellow for signs.
- Numbers line up in columns.
