# CVKG Component Index

The component index is generated from the code and lives at the repository
root: [COMPONENTS.md](../COMPONENTS.md).

It lists every type that implements `cvkg_core::View`, under its standard
English name, grouped by category. Regenerate it with:

```bash
python3 tools/gen_component_index.py > COMPONENTS.md
```
