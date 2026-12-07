// The site's pages, in the order the side navigation shows them.
export interface NavPage {
  title: string;
  href: string;
}
export interface NavSection {
  heading: string;
  pages: NavPage[];
}

/// The four section links of the top bar. They show on every page. Each `href` is a page that `NAV` holds.
export const TOP: NavPage[] = [
  { title: 'Quick Start', href: '/quick-start/' },
  { title: 'Playground', href: '/playground/' },
  { title: 'Language', href: '/language/' },
  { title: 'Reference', href: '/reference/cli/' }
];

export const NAV: NavSection[] = [
  {
    heading: 'Get started',
    pages: [
      { title: 'Quick Start', href: '/quick-start/' },
      { title: 'moveby in a Vite app', href: '/vite/' }
    ]
  },
  {
    heading: 'Try it',
    pages: [
      { title: 'Playground', href: '/playground/' },
      { title: 'Showcase', href: '/showcase/' }
    ]
  },
  {
    heading: 'Learn moveby',
    pages: [
      { title: 'Scenes in moveby-lang', href: '/language/' },
      { title: 'Lighting a scene', href: '/lighting/' }
    ]
  },
  {
    heading: 'Reference',
    pages: [
      { title: 'The moveby command', href: '/reference/cli/' },
      { title: 'The JavaScript API', href: '/reference/api/' },
      { title: 'The road file', href: '/reference/road-file/' },
      { title: 'The atlas file and the font', href: '/reference/atlas-file/' },
      { title: 'Error codes', href: '/reference/errors/' }
    ]
  },
  {
    heading: 'More',
    pages: [
      { title: 'Benchmark', href: '/benchmark/' },
      { title: 'Planned', href: '/planned/' },
      { title: 'Privacy', href: '/privacy/' }
    ]
  }
];
