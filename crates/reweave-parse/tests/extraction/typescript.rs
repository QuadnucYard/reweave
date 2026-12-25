//! TypeScript and TSX extraction checks.

use super::*;

#[test]
fn typescript_and_tsx_extraction_covers_types_namespaces_and_ambient_decls() {
    let ts_source = "\
import type { Foo } from \"./foo\";

export interface Service {
  readonly id: string;
  run(input: number): void;
}

export type Result<T> = { ok: true; value: T } | { ok: false };

export enum Status {
  Idle = 0,
  Running = 1,
}

export namespace Util {
  export function helper(): number {
    return 42;
  }
}

export class Client {
  private token: string = \"\";
  public fetch(): void {}
}

declare function externalFn(x: number): void;
";
    let forest = forest_for_path("src/service.ts", ts_source);
    assert!(
        forest.diagnostics().is_empty(),
        "{:?}",
        forest.diagnostics()
    );

    assert_eq!(
        forest.entity(named(&forest, "Service")).category,
        EntityCategory::Type
    );
    assert_eq!(
        forest.entity(named(&forest, "Result")).category,
        EntityCategory::Type
    );
    assert_eq!(
        forest.entity(named(&forest, "Status")).category,
        EntityCategory::Type
    );
    assert_eq!(
        forest.entity(named(&forest, "Idle")).category,
        EntityCategory::Member
    );
    assert_eq!(
        forest.entity(named(&forest, "Util")).category,
        EntityCategory::Container
    );
    assert_eq!(
        forest.parent(named(&forest, "helper")),
        Some(named(&forest, "Util"))
    );
    assert_eq!(
        forest.entity(named(&forest, "run")).category,
        EntityCategory::Callable
    );
    assert_eq!(
        forest.entity(named(&forest, "id")).category,
        EntityCategory::Member
    );
    assert_eq!(
        forest.entity(named(&forest, "token")).category,
        EntityCategory::Member
    );
    let ext = named(&forest, "externalFn");
    assert_eq!(
        forest.entity(ext).syntax_kind.as_ref(),
        "function_signature"
    );
    assert!(
        forest
            .source_text(FileId(0), forest.entity(ext).extent.full)
            .starts_with("declare function externalFn")
    );

    let tsx_source = "\
export interface Props { label: string }
export function Button({ label }: Props) {
  return <button>{label}</button>;
}
";
    let tsx = forest_for_path("src/Button.tsx", tsx_source);
    assert!(tsx.diagnostics().is_empty(), "{:?}", tsx.diagnostics());
    assert_eq!(
        tsx.entity(named(&tsx, "Button")).category,
        EntityCategory::Callable
    );
}

#[test]
fn triple_slash_reference_directive_does_not_attach_as_doc_comment() {
    let source = "\
/// <reference types=\"node\" />
export function load() {
  return 1;
}
";
    let forest = forest_for_path("src/env.ts", source);
    let load = named(&forest, "load");
    let full = forest.source_text(FileId(0), forest.entity(load).extent.full);
    assert!(full.starts_with("export function load"), "{full}");
    assert!(!full.contains("reference"), "{full}");
}

#[test]
fn bare_enum_members_are_extracted() {
    let source = "export enum Color {\n  Red,\n  Green,\n  Blue = 2,\n}\n";
    for path in ["src/color.ts", "src/color.tsx"] {
        let forest = forest_for_path(path, source);
        let color = named(&forest, "Color");
        for member in ["Red", "Green", "Blue"] {
            let id = named(&forest, member);
            assert_eq!(
                forest.entity(id).category,
                EntityCategory::Member,
                "{path}: {member}"
            );
            assert_eq!(forest.parent(id), Some(color), "{path}: {member}");
        }
    }
}
