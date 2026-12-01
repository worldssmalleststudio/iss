"""PARITY.md table parser used by tools/sync_starlight_content.py."""

import os


def parse_parity_md(repo_root: str) -> dict:
    """Auto-parse root PARITY.md into structured methodology metadata and all fixture rows."""
    parity_path = os.path.join(repo_root, "PARITY.md")
    with open(parity_path, encoding="utf-8") as f:
        lines = f.readlines()

    meta = []
    rows = []
    overall = ""
    in_table = False
    for raw in lines:
        line = raw.strip()
        if line.startswith("- **") and not in_table:
            meta.append(line[2:])
        elif line.startswith("| `page_"):
            in_table = True
            cols = [c.strip() for c in line.strip("|").split("|")]
            if len(cols) >= 8:
                rows.append(
                    {
                        "fixture": cols[0].strip("`"),
                        "page": cols[1],
                        "viewport": cols[2].strip("`"),
                        "match_tol": cols[3].replace("**", ""),
                        "exact": cols[4],
                        "mae": cols[5],
                        "threshold": cols[6],
                        "status": cols[7],
                    }
                )
        elif line.startswith("**Overall Mean Parity:**"):
            overall = line

    return {"meta": meta, "rows": rows, "overall": overall}
