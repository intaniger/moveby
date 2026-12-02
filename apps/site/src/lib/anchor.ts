/// A schema pointer as an HTML id.
export const anchorOf = (pointer: string) => 't-' + pointer.replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '');
