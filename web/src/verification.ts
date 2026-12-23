import type { TimelineEntry } from "./types";

export type VerificationCheck = {
  name: string;
  passed: boolean;
  detail: string;
};

export type ToolVerification = {
  passed: boolean;
  checks: VerificationCheck[];
  passedCount: number;
  total: number;
  shape: string;
  volume: string;
  area: string;
  bbox: string;
  topology: string;
  mesh: string;
  editedFeature: string;
};

export type LatestVerification = ToolVerification & {
  tool: string;
  checkpoint: string;
};

const KNOWN_CHECKS = ["topology", "boundary", "mesh", "volume", "surface_area"];

function readKeyValues(output: string): Map<string, string> {
  const values = new Map<string, string>();
  for (const raw of output.split(/\r?\n/)) {
    const line = raw.trim();
    const separator = line.indexOf(":");
    if (separator <= 0) {
      continue;
    }
    const key = line.slice(0, separator).trim().toLowerCase();
    const value = line.slice(separator + 1).trim();
    if (!values.has(key)) {
      values.set(key, value);
    }
  }
  return values;
}

export type ToolEnvelopeEvidence = {
  id?: string;
  document_id?: string;
  revision_id?: number;
  unit?: string;
  source?: string;
  geometry_passed?: boolean;
  intent_configured?: boolean;
  intent_passed?: boolean;
  created_at?: number;
};

export type ToolEnvelope = {
  version: number;
  tool: string;
  ok: boolean;
  message: string;
  metrics: Record<string, unknown>;
  verification: { passed?: boolean; summary?: string } | null;
  hints: string[];
  docs: string[];
  checkpoint: string;
  document_id?: string;
  revision_id?: number;
  unit?: string;
  evidence_id?: string;
  evidence?: ToolEnvelopeEvidence | null;
};

export function parseToolEnvelope(output: string): ToolEnvelope | null {
  const trimmed = output.trim();
  if (!trimmed.startsWith("{")) {
    return null;
  }
  try {
    const parsed = JSON.parse(trimmed) as Partial<ToolEnvelope>;
    if (typeof parsed.message !== "string" || typeof parsed.ok !== "boolean") {
      return null;
    }
    return {
      version: typeof parsed.version === "number" ? parsed.version : 1,
      tool: typeof parsed.tool === "string" ? parsed.tool : "",
      ok: parsed.ok,
      message: parsed.message,
      metrics:
        parsed.metrics && typeof parsed.metrics === "object"
          ? (parsed.metrics as Record<string, unknown>)
          : {},
      verification:
        parsed.verification && typeof parsed.verification === "object"
          ? (parsed.verification as { passed?: boolean; summary?: string })
          : null,
      hints: Array.isArray(parsed.hints) ? parsed.hints.map(String) : [],
      docs: Array.isArray(parsed.docs) ? parsed.docs.map(String) : [],
      checkpoint: typeof parsed.checkpoint === "string" ? parsed.checkpoint : "",
      document_id: typeof parsed.document_id === "string" ? parsed.document_id : undefined,
      revision_id: typeof parsed.revision_id === "number" ? parsed.revision_id : undefined,
      unit: typeof parsed.unit === "string" ? parsed.unit : undefined,
      evidence_id: typeof parsed.evidence_id === "string" ? parsed.evidence_id : undefined,
      evidence:
        parsed.evidence && typeof parsed.evidence === "object"
          ? (parsed.evidence as ToolEnvelopeEvidence)
          : null,
    };
  } catch {
    return null;
  }
}

export function parseToolVerification(output: string): ToolVerification | null {
  if (!output) {
    return null;
  }
  const envelope = parseToolEnvelope(output);
  const text = envelope ? envelope.message : output;
  const match = /verification:\s*(PASS|FAIL)\s*\(([^)]*)\)/i.exec(text);
  if (!match) {
    return null;
  }
  const passed = match[1].toUpperCase() === "PASS";
  const summary = match[2].trim();
  const checks: VerificationCheck[] = KNOWN_CHECKS.map((name) => ({
    name,
    passed: true,
    detail: "",
  }));
  const byName = new Map(checks.map((check) => [check.name, check]));

  if (!passed) {
    const failures = summary
      .split(";")
      .map((item) => item.trim())
      .filter(Boolean);
    if (failures.length === 0) {
      for (const check of checks) {
        check.passed = false;
      }
    } else {
      for (const failure of failures) {
        const separator = failure.indexOf(":");
        const name = (separator > -1 ? failure.slice(0, separator) : failure).trim();
        const detail = separator > -1 ? failure.slice(separator + 1).trim() : "";
        const key = name.toLowerCase();
        const existing = byName.get(key);
        if (existing) {
          existing.passed = false;
          existing.detail = detail;
        } else {
          const check: VerificationCheck = { name: key, passed: false, detail };
          checks.push(check);
          byName.set(key, check);
        }
      }
    }
  } else if (summary) {
    for (const raw of summary.split(",")) {
      const name = raw.trim().toLowerCase();
      if (name && !byName.has(name)) {
        const check: VerificationCheck = { name, passed: true, detail: "" };
        checks.push(check);
        byName.set(name, check);
      }
    }
  }

  const values = readKeyValues(text);
  const passedCount = checks.filter((check) => check.passed).length;
  return {
    passed,
    checks,
    passedCount,
    total: checks.length,
    shape: values.get("shape") ?? "",
    volume: values.get("volume") ?? "",
    area: values.get("mesh_area") ?? "",
    bbox: values.get("bbox") ?? "",
    topology: values.get("topology") ?? "",
    mesh: values.get("mesh") ?? "",
    editedFeature: values.get("edited_feature") ?? "",
  };
}

export function findLatestVerification(timeline: TimelineEntry[]): LatestVerification | null {
  for (let index = timeline.length - 1; index >= 0; index -= 1) {
    const entry = timeline[index];
    if (entry.kind !== "tool") {
      continue;
    }
    const parsed = parseToolVerification(entry.output);
    if (parsed) {
      return {
        ...parsed,
        tool: entry.tool,
        checkpoint: entry.checkpoint || "",
      };
    }
  }
  return null;
}
