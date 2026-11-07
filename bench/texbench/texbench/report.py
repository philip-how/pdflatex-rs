"""Portable JSON, JUnit, and static HTML with page-level debugging artifacts."""

from __future__ import annotations

from decimal import Decimal, ROUND_DOWN
import html
import json
from pathlib import Path
import xml.etree.ElementTree as ET


def summary(cases: list[dict]) -> dict:
    if not cases:
        raise ValueError("An empty suite cannot pass")
    gate = sum(c.get("status") == "passed" for c in cases)
    target = sum(c.get("target_passed") is True for c in cases)
    near = sum(c.get("near_passed") is True for c in cases)
    auxiliary = sum(c.get("auxiliary", {}).get("passed") is True for c in cases)
    byte_identical = sum(c.get("byte_equal") is True for c in cases)
    # Never round 99.9999... to 100. Only actual passes contribute.
    percent = (Decimal(gate * 100) / Decimal(len(cases))).quantize(Decimal("0.0001"), rounding=ROUND_DOWN)
    return {"total": len(cases), "passed": gate, "failed": len(cases) - gate,
            "gate_passed_cases": gate, "target_passed_cases": target,
            "near_passed_cases": near, "auxiliary_passed_cases": auxiliary,
            "byte_identical_cases": byte_identical,
            "pass_percent": str(percent), "perfect": gate == len(cases)}


def brief(case: dict) -> str:
    if case.get("error"):
        return case["error"]
    lines = []
    comparison = case.get("comparison", {})
    for issue in comparison.get("issues", []):
        lines.append(f"{issue['kind']}: {issue.get('hint', '')}")
        for difference in issue.get("differences", [])[:3]:
            lines.append(f"  {difference['path']}: {difference['reference']!r} != {difference['candidate']!r}")
    auxiliary = case.get("auxiliary", {})
    for difference in auxiliary.get("differences", [])[:5]:
        lines.append(f"aux pass {difference['pass']} {difference['file']}: "
                     f"reference={difference['reference_sha256']} candidate={difference['candidate_sha256']}")
    target = comparison.get("target_pages", [])
    if target and not comparison.get("target_passed", False):
        bad = [p for p in target if not p.get("identical")][:3]
        lines.append("target content streams differ on pages: " +
                     ", ".join(str(p["page"]) for p in bad))
    for page in comparison.get("pages", []):
        if "missing_from" in page:
            lines.append(f"page {page['page']}: missing from {page['missing_from']}")
            continue
        if page["counts"]:
            lines.append(f"page {page['page']}: " + ", ".join(f"{k}={v}" for k, v in page["counts"].items()))
            raster = page.get("raster", {})
            if raster and not raster["exact"]:
                lines.append(f"  pixels changed: {raster['changed_pixels']}/{raster['total_pixels']}; "
                             f"{raster.get('changed_fraction_foreground', 0):.6%} of foreground union; "
                             f"bbox (pt): {raster['bbox_points']}; near={raster.get('near')}")
            for detail in page.get("details", [])[:3]:
                lines.append("  " + json.dumps(detail, ensure_ascii=True)[:1200])
            for match in page.get("source_locations", []):
                lines.append(f"  source: {match['file']}:{match['line']} {match.get('excerpt', '')}")
    if case.get("byte_equal"):
        lines.append("byte-identical PDFs (informational)")
    return "\n".join(lines) or "Gate and auxiliary files match"


def write_reports(report: dict, output: Path) -> None:
    output.mkdir(parents=True, exist_ok=True)
    report["summary"] = summary(report["cases"])
    (output / "report.json").write_text(json.dumps(report, indent=2, ensure_ascii=True) + "\n")
    s = report["summary"]
    suite = ET.Element("testsuite", name="texbench", tests=str(s["total"]),
                       failures=str(s["failed"]), skipped="0")
    for case in report["cases"]:
        test = ET.SubElement(suite, "testcase", name=case["id"], classname=case.get("suite", "pdf"))
        if case["status"] != "passed":
            failure = ET.SubElement(test, "failure", type=case["status"],
                                    message=brief(case).splitlines()[0][:500])
            failure.text = brief(case)
    ET.indent(suite)
    ET.ElementTree(suite).write(output / "junit.xml", encoding="utf-8", xml_declaration=True)
    esc = lambda value: html.escape(str(value), quote=True)

    def link(path: str | Path, label: str) -> str:
        path = Path(path).resolve()
        try:
            href = path.relative_to(output.resolve()).as_posix()
        except ValueError:
            href = path.as_uri()
        return f'<a href="{esc(href)}">{esc(label)}</a>'

    parts = ["<!doctype html><html lang='en'><meta charset='utf-8'><title>TeX benchmark</title>",
             "<style>body{font:16px system-ui;max-width:1400px;margin:2rem auto;padding:0 1rem;background:#fafafa;color:#17212b}"
             "pre{white-space:pre-wrap;overflow-wrap:anywhere;background:#eee;padding:1rem}img{max-width:100%;border:1px solid #ccc}"
             "section{border-top:2px solid #aaa;margin-top:2rem}.images{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:1rem}"
             "a{color:#1556a3}summary{cursor:pointer}table{border-collapse:collapse}td,th{border:1px solid #bbb;padding:.25rem .5rem}"
             ".ok{color:#0a6b2d;font-weight:bold}.bad{color:#a11212;font-weight:bold}dt{font-weight:bold}</style>",
             f"<h1>TeX benchmark: {s['gate_passed_cases']}/{s['total']} gate passes ({s['pass_percent']}%)</h1>",
             f"<p>Contract <code>{esc(report.get('contract'))}</code>, variant <code>{esc(report.get('variant'))}</code>, "
             f"candidate <code>{esc(report.get('candidate'))}</code>. "
             f"Target-level content-stream matches: {s['target_passed_cases']}/{s['total']}. "
             f"Near-raster cases: {s['near_passed_cases']}/{s['total']}. "
             f"Auxiliary-file matches: {s['auxiliary_passed_cases']}/{s['total']}. "
             f"Byte-identical: {s['byte_identical_cases']}/{s['total']} (informational only).</p>",
             "<p>The gate is PLAN Compatibility profile item 1. Target is item 2 (decompressed, whitespace-normalised page content streams). "
             "The near metric is reported only and never gates. Byte equality is information only.</p>",
             link(output / "report.json", "JSON report") + " · " + link(output / "junit.xml", "JUnit report")]
    parts.append("<table><tr><th>case</th><th>status</th><th>gate</th><th>target</th><th>near</th><th>aux</th><th>bytes</th></tr>")
    for case in report["cases"]:
        def flag(value):
            return f"<span class='{'ok' if value else 'bad'}'>{'pass' if value else 'fail'}</span>"
        parts.append(f"<tr><td>{esc(case['id'])}</td><td>{esc(case['status'])}</td>"
                     f"<td>{flag(case.get('status') == 'passed')}</td>"
                     f"<td>{flag(case.get('target_passed') is True)}</td>"
                     f"<td>{flag(case.get('near_passed') is True)}</td>"
                     f"<td>{flag(case.get('auxiliary', {}).get('passed') is True)}</td>"
                     f"<td>{flag(case.get('byte_equal') is True)}</td></tr>")
    parts.append("</table>")
    for case in report["cases"]:
        parts.append(f"<section><h2>{esc(case['id'])}: {esc(case['status'])}</h2><pre>{esc(brief(case))}</pre>")
        for name in ("reference", "candidate"):
            path = output / case["id"] / name
            if path.is_dir():
                parts.append(link(path, f"{name} build files and logs") + " ")
        comparison = case.get("comparison", {})
        parts.append(f"<p>Gate: {esc(comparison.get('gate_passed', 'unavailable'))}; "
                     f"target: {esc(comparison.get('target_passed', 'unavailable'))}; "
                     f"near: {esc(comparison.get('near_passed', 'unavailable'))}; "
                     f"auxiliary: {esc(case.get('auxiliary', {}).get('passed', 'unavailable'))}; "
                     f"byte-identical: {esc(comparison.get('byte_equal', 'unavailable'))}</p>")
        for page in comparison.get("pages", []):
            parts.append(f"<details><summary>Page {page['page']}: {esc(page.get('counts', page.get('missing_from', '')))}</summary>")
            parts.append(f"<pre>{esc(json.dumps(page.get('source_locations', []), indent=2))}</pre><div class='images'>")
            for name, path in page.get("raster", {}).get("artifacts", {}).items():
                href = Path(path).resolve().relative_to(output.resolve()).as_posix()
                parts.append(f"<figure><figcaption>{esc(name)}</figcaption><a href='{esc(href)}'>"
                             f"<img loading='lazy' src='{esc(href)}' alt='{esc(name)} page {page['page']}'></a></figure>")
            parts.append("</div></details>")
        parts.append("</section>")
    parts.append("</html>")
    (output / "report.html").write_text("\n".join(parts) + "\n")
