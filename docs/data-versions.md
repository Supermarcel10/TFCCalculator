# Versioned data format

Game data under `src/data` is organised per mod/pack and per version, and is
stored as a **full base dataset plus per-version patches** so that versions
sharing almost-identical data don't duplicate it.

## Folder layout

```
src/data/
├── gameversions.json
├── mod/<id>/<gameVersion>_<version>/{minerals,outputs}.json   # full files
└── modpack/<id>/<gameVersion>_<version>/
        ├── minerals.json + outputs.json                       # chain base (oldest version)
        └── patch.json                                         # newer versions
```

A version folder contains **either** the two full files (`minerals.json` and
`outputs.json`, the oldest version in a chain) **or** a single `patch.json`
that describes the difference from a previous version.

## Patch format

```json
{
  "base": "1.20.x_0.11.16",
  "minerals": {
    "aluminium_silicate": {
      "upsert": [{ "name": "Mica Dust", "yield": 57 }],
      "remove": ["Some Removed Ore"]
    }
  },
  "outputs": {
    "metals": { "upsert": [{ "name": "lead", "default": ["ingot"] }] },
    "alloys": { "upsert": [{ "name": "invar", "components": [ /* ... */ ] }] }
  }
}
```

- `base` is the previous version folder name (e.g. `1.20.x_0.11.16`).
- `minerals` is keyed by output name; each section patches the ordered entry
  list for that output.
- `outputs.metals` / `outputs.alloys` patch the corresponding top-level arrays.
- Entries are identified by their `name` field.

### Section semantics

1. `remove`: drop entries by `name` (applied first).
2. `upsert`: for each entry, fields present replace the existing entry's
   fields, absent fields are inherited, and arrays replace wholesale. Entries
   whose `name` doesn't exist yet are appended.

## Resolution

The loders resolve a version by recursively walking its `base` chain back to
the full files, applying patches at each step. They merge raw JSON before
deserialising, so the resolved shapes are identical to the previous full-file
format.

## Adding a new version

1. Create `src/data/<mod|modpack>/<id>/<gameVersion>_<version>/patch.json`
   pointing `base` at the previous version.
2. Add only the changed entries.
3. Register the version in `src/data/gameversions.json`.
4. Run `cargo test` and `pnpm test` (ensure the era spot-checks pass)
