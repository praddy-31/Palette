# Bluetooth fixtures

`<case>.pmset.txt` is `pmset -g accps`; `<case>.bluetooth.json` is
`system_profiler SPBluetoothDataType -json`. All names and ids are made up; addresses, serials,
firmware and vendor/product ids are left out.

- Shapes seen on a real Mac (macOS 27): `none`, `headset`, `headset-keyboard`, `headset-low`,
  `phone-no-battery` (a BLE device with no type and no battery).
- Made up, never seen: `airpods`, `airpods-named-parts`, `speaker`, `mouse`, `same-name`,
  `odd-names`. How `pmset` names AirPods parts is not known, hence two variants.
