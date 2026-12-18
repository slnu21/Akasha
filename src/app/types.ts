// Rust `akasha_core::view::Snapshot` 의 JSON 모양. 비어 있는 배열은 직렬화에서 빠질 수 있다(선택 필드).

export interface Stamp {
  by: string;
  at: string;
}

export type RuleStatus = "global" | "project" | "candidate" | "retired";

export interface Rule {
  id: string;
  title: string;
  body?: string;
  domain: string;
  status: RuleStatus;
  scope: { text: string; projects?: string[]; stacks?: string[] };
  rationale: string;
  evidence?: { ref: string; note?: string }[];
  appliesTo?: string[];
  weakAt?: string[];
  exemplars?: string[];
  supersedes?: string[];
  created: Stamp;
  approved?: Stamp;
  updated?: Stamp;
}

export interface Decision {
  id: string;
  title: string;
  rationale: string;
  status: "active" | "superseded";
  supersededBy?: string;
  affects?: string[];
  justifies?: string[];
  decided: Stamp;
}

export interface Exemplar {
  id: string;
  title: string;
  project: string;
  location?: { files?: string[]; screen?: string; image?: string };
  demonstrates: string[];
  evidence?: string[];
  created: Stamp;
}

export interface Conflict {
  id: string;
  topic: string;
  members: { ref: string; claim: string }[];
  status: "open" | "resolved" | "dismissed";
  proposal?: { text: string; scope?: string; by: string };
  resolution?: { kind: string; rules?: string[]; adopted?: string; note?: string; by: string; at: string };
  created: Stamp;
}

export interface ProjectView {
  id: string;
  name: string;
  path: string;
  stack: string[];
  firstCommit: string | null;
  lastCommit: string | null;
  commits: number | null;
  branch: string | null;
  hasTasks: boolean;
  missing: boolean;
  rating: "exemplary" | "ok" | "problem" | null;
  ratingReason: string | null;
  scanned: string;
}

export interface MemoryView {
  ref: string;
  short: string;
  name: string;
  description: string | null;
  kind: string | null;
  modified: string | null;
  path: string;
  project: string | null;
}

export interface Snapshot {
  knowledgeDir: string;
  projects: ProjectView[];
  rules: Rule[];
  decisions: Decision[];
  exemplars: Exemplar[];
  conflicts: Conflict[];
  memories: MemoryView[];
  warnings: { target: string; message: string }[];
}

export type LoadResult =
  | { status: "ok"; snapshot: Snapshot }
  | { status: "notConfigured"; message: string }
  | { status: "error"; message: string };
