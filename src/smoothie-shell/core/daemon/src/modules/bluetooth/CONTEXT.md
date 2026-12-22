# bluetooth

`bluetooth` (INTERFACE 3.8) reads the adapter and devices from BlueZ's object manager
on the system bus (`util/objmgr.rs`), as the bar's Bluetooth source and the Bluetooth panel show
them. `view.rs` holds the device kinds, glyphs, battery, the panel's rows and lists, the
details page and the bar's Bluetooth source. Golden-tested by `goldens/bluetooth.jsonl`
(recorded over made-up BlueZ objects).

## Reading

GetManagedObjects with NO_AUTO_START (asking never starts bluetoothd) and BlueZ's signals.

## Acting (actions.rs, agent.rs)

A core that may act exports `org.bluez.Agent1` at `/com/smoothielinux/shell/bluetooth_agent` once and
registers it (`KeyboardDisplay`) whenever the object mirror goes from no BlueZ to BlueZ. It never
calls RequestDefaultAgent: RegisterAgent alone puts an agent in BlueZ's default queue (the first
one registered heads it, later ones wait behind), and smoothie-link's agent asks to head it only while
its pairing window is open, then unregisters, so BlueZ falls back to this one. Another agent that
registered first (a terminal's) keeps Connect's questions; this core doesn't take them from it.

Being registered all the time means BlueZ hands this agent every request, from any device, and
the adapter stays bondable. So `answers_for` is the whole gate, and it answers only bluetoothd's
name owner:

- the device of a pairing this core started: every question, authorisation (Just Works consent,
  AuthorizeService) granted without a prompt;
- a device this core is connecting: code questions only. A device that lost its key re-pairs
  inside Connect and asks for a numeric comparison (BlueZ sends Connect's auth to the default
  agent; the bonding agent is used only for Pair). The prompt says `again: true` (the device is
  still Paired here).
- everything else is Rejected: strangers, and authorisation for untrusted devices, which smoothie-link
  relies on to keep phones' audio out (src/smoothie-link/bluetooth/CONTEXT.md).

BlueZ refuses a Just Works re-pair of a paired device before asking any agent
(`JustWorksRepairing=never`), so headphones and speakers that lost their key only ever fail
Connect with `br-connection-key-missing` / `le-connection-key-missing`. That marks the row
`forgot` while it stays paired and not connected, and the ui offers Pair Again: RemoveDevice,
then Pair once discovery finds the device unpaired at its path. BlueZ drops the old object before
RemoveDevice replies, so only an object seen after the reply counts. For 2 min it waits for the
device (pairing only while the panel shows, so closing it to reach the device is fine), and the
state carries `note`; bluetooth.cancel_pair, the adapter going off, or acting on the device by hand
stops it; not found, `error`. It is never automatic, and never matches by name: a device spoofing
the address fails Connect the same way, and a Pair this core starts accepts Just Works without
asking, so a same-named stranger (or an LE device back under a new private address) is left in
the list for the user to tap.

It discovers (SetDiscoveryFilter `DuplicateData: false`, then StartDiscovery) while `bluetooth`
is shown and the adapter is on, and stops when the panel goes.

- Pair, then Trusted, then Connect, one pairing at a time. Calling it off (prompt.cancel,
  .cancel_pair, the panel closing) sends CancelPairing.
- One prompt at a time: a question from another device while one is open is Canceled, so a
  connect asking for a code never cancels a pairing's prompt.
- Prompts `bt.confirm`, `bt.pin`, `bt.passkey` wait for prompt.answer; `bt.pin_shown` and
  `bt.passkey_shown` are only shown (BlueZ is answered at once) and go when the pairing ends.
  With the panel hidden BlueZ gets `Canceled "the panel closed"`; authorisation is granted.
- Rows carry `busy` (connecting, disconnecting, pairing, forgetting) and the words for a failure for 8 s
  (`error`); those replies are `{connected|disconnected|paired, error?}`. Power and forget
  failures answer `failed` and stand as `error` in the state for 8 s.
- The front door's `send bluetooth connect|disconnect|pair|forget NAME` finds the device by name or
  address (case-insensitive) and does what a click does.

## Sounds

`device-added` / `device-removed` when any device's Connected turns true / false, on any
adapter; the first mirror after the module starts (or after bluetoothd went away) is only the
baseline.

## Naming and order

- A device's name is its Alias, else Name, else Address, else "?" (the bar
  says "a device", `bluetooth.paired` says "Device").
- The panel reads the first powered adapter (else the first); its devices are those on that
  adapter. The bar's devices are every connected one, on any adapter.
- The other devices keep their order until the set of them changes; then they are put in path
  order and sorted nearest first by RSSI with a stable sort.
- A device's battery is a number (`battery`, as BlueZ last reported it) with the shared charge fields
  (`util/charge.rs`), `low` at Lock & Sleep's `warn_at` (idle/CONTEXT.md); the ui draws the mark
  and the percent.
- The details pages walk every paired device in path order; the rows put the connected ones
  first, so the goldens compare the pages by path.
