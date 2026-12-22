# smoothie-power-state

What the machine's power supplies and lid say, read under a given root so tests point it at a
fixture: `battery` (all batteries, gauges, status), `lid` (is any lid shut) and `mains` (is a
Mains supply online).

Its own crate so `smoothie-store` reads the same answers without depending on `smoothie-core-kit`; the
daemon and kit import it directly. `battery.rs`'s notes are in `daemon/src/util/CONTEXT.md`
("battery").
