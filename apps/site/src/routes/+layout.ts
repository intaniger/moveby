// Every page prerenders to a file. `trailingSlash: 'always'` makes each page a folder with an index.html,
// so a static host serves it without a rewrite rule.
export const prerender = true;
export const trailingSlash = 'always';
