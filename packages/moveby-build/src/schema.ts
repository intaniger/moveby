// What a validator's fault says, for each schema this package reads (decision 80): where it is in the
// file, and what is wrong in the validator's own words. One home for the two sentences. The reader of
// the road and the reader of the atlas both call it.
import type { ErrorObject, ValidateFunction } from "ajv/dist/2020";

/// One fault of shape: its place in the file, and what is wrong.
export interface ShapeFault {
  /// The fault's place in the file, as a JSON pointer: `/lanes/0/from`.
  readonly path: string;
  /// For a person.
  readonly message: string;
}

/// The validator's first fault on `json`. `undefined` when the file matches the schema. `fallback` is
/// the message for the day the validator refuses a file and names no fault.
export function shapeFault(
  validate: ValidateFunction,
  json: unknown,
  fallback: string,
): ShapeFault | undefined {
  if (validate(json)) {
    return undefined;
  }
  const fault = validate.errors?.[0];
  if (fault === undefined) {
    return { path: "/", message: fallback };
  }
  return { path: faultPath(fault), message: describe(fault) };
}

/// Where the fault is. A missing key is reported at the key, not at the object that lacks it.
function faultPath(fault: ErrorObject): string {
  const base = fault.instancePath;
  if (fault.keyword === "required") {
    return `${base}/${String((fault.params as Record<string, unknown>).missingProperty)}`;
  }
  return base || "/";
}

/// What is wrong, in the validator's words. The validator names the rule. For four keywords the value
/// at fault says more, so it is put in.
function describe(fault: ErrorObject): string {
  const params = fault.params as Record<string, unknown>;
  switch (fault.keyword) {
    case "additionalProperties":
      return `has the unknown key "${String(params.additionalProperty)}"`;
    case "required":
      return `is missing "${String(params.missingProperty)}"`;
    case "enum":
      return `is not one of ${(params.allowedValues as string[]).join(", ")}`;
    case "const":
      return `is not ${JSON.stringify(params.allowedValue)}`;
    default:
      return fault.message ?? "does not match the schema";
  }
}
