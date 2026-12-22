# smoothie-hw

Changes Smoothie makes only on the machines that need them.

## Words

**Hardware fix**:
A change only some hardware needs (a module option for one Wi-Fi chip, a kernel parameter for
one laptop model, a driver probed again after every hibernate), shipped as its own `smoothie-hw-ID`
package and installed only on a machine its match fits.
_Avoid_: quirk, tweak, helper, workaround, per-machine helper

**Match**:
What a hardware fix fits: the hardware ids, firmware names, processor or chassis it is for
(`[[when]]`), and what takes a machine back out (`[[unless]]`).
_Avoid_: detection, rule, profile
