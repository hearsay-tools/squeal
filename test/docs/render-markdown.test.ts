/**
 * Row 005-170 (spec 005 D6): the catalog's Markdown, from fixture data. The real
 * `reference/*.json` files and the four installed copies are `render-catalog.test.ts`'s.
 */
import { describe, expect, it } from "vitest";
import type { Reference } from "../../scripts/reference-format.js";
import { renderCatalog } from "../../scripts/reference-render.js";

const reference: Reference = {
  commands: [
    {
      name: "--help",
      description: "Lists the commands.",
      example: "squeal --help",
      flags: [],
    },
    {
      name: "ci proof",
      description: "Says whether CI already passed a tree-equal commit; `--json` for machines.",
      example: "squeal ci proof --json",
      flags: [
        { name: "--json", description: "Prints JSON." },
        { name: "--commit <sha>", description: "The commit to prove, not `HEAD`." },
      ],
    },
  ],
  repository: [
    { name: "checks", description: "The check groups.", default: "required" },
    { name: "ci.proof.ignore", description: "Paths proof ignores.", default: "[]" },
  ],
  host: [{ name: "capacity.hostSlots", description: "Host permits.", default: "automatic" }],
  pools: [{ name: "pools.<name>.provider", description: "The provider.", default: '"ssh"' }],
};

const EXPECTED = `# Squeal reference

The public commands of \`squeal\` with their flags, and the settings of \`squeal.config.json\`, the host config and \`pools.json\` with their defaults. For the version installed here, \`squeal --version\` names it and \`squeal <command> --help\` gives its own help.

## Commands

### \`squeal --help\`

Lists the commands.

Example: \`squeal --help\`

### \`squeal ci proof\`

Says whether CI already passed a tree-equal commit; \`--json\` for machines.

Example: \`squeal ci proof --json\`

| Flag | Meaning |
| --- | --- |
| \`--json\` | Prints JSON. |
| \`--commit <sha>\` | The commit to prove, not \`HEAD\`. |

## Repository settings

\`squeal.config.json\` at the repository root: this repository's checks and policy.

| Setting | Default | Meaning |
| --- | --- | --- |
| \`checks\` | required | The check groups. |
| \`ci.proof.ignore\` | \`[]\` | Paths proof ignores. |

## Host settings

\`~/.config/squeal/config.json\`, or \`$XDG_CONFIG_HOME/squeal/config.json\` when \`XDG_CONFIG_HOME\` is an absolute path: this machine's settings for every repository.

| Setting | Default | Meaning |
| --- | --- | --- |
| \`capacity.hostSlots\` | automatic | Host permits. |

## Pool settings

\`pools.json\` beside the host settings: the remote machines tests may run on. Ask the user before enabling remote execution: it transfers files, provisions machines and can incur billing.

| Setting | Default | Meaning |
| --- | --- | --- |
| \`pools.<name>.provider\` | \`"ssh"\` | The provider. |
`;

describe("the catalog", () => {
  it("renders the four sections in source order", () => {
    expect(renderCatalog(reference)).toBe(EXPECTED);
  });

  it("is the same text for the same input: no version, date or machine", () => {
    expect(renderCatalog(structuredClone(reference))).toBe(renderCatalog(reference));
    expect(renderCatalog(reference)).not.toMatch(/\d{4}-\d{2}-\d{2}|\d+\.\d+\.\d+|\/home\//);
    expect(renderCatalog(reference)).not.toMatch(/ \n|\r|\n\n\n/);
  });

  it("escapes Markdown in prose and pipes in table cells, and keeps inline code", () => {
    const text = renderCatalog({
      ...reference,
      commands: [
        {
          name: "run",
          description: "Runs *all* [checks] <now> & more_or_less, ~maybe~; keeps `a|b *c*`.",
          example: "squeal run --all | cat",
          flags: [{ name: "--x|y", description: "Either; `p|q` too." }],
        },
      ],
      repository: [{ name: "a", description: "Not `#1` or 1.", default: "1" }],
    });
    expect(text).toContain(
      "\n\nRuns \\*all\\* \\[checks\\] \\<now\\> \\& more\\_or\\_less, \\~maybe\\~; keeps `a|b *c*`.\n\n",
    );
    expect(text).toContain("Example: `squeal run --all | cat`\n");
    expect(text).toContain("| `--x\\|y` | Either; `p\\|q` too. |\n");
    expect(text).toContain("| `a` | `1` | Not `#1` or 1. |\n");
  });

  it("escapes a description that would start a list or a numbered list", () => {
    const at = (description: string) =>
      renderCatalog({
        ...reference,
        commands: [{ name: "x", description, example: "squeal x", flags: [] }],
      });
    expect(at("- not a list")).toContain("\n\n\\- not a list\n\n");
    expect(at("+ not a list")).toContain("\n\n\\+ not a list\n\n");
    expect(at("12. not a list")).toContain("\n\n12\\. not a list\n\n");
    expect(at("3) not a list")).toContain("\n\n3\\) not a list\n\n");
  });
});
