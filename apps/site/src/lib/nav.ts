// The site's pages, in the order the side navigation shows them.
export interface NavPage {
  title: string;
  href: string;
}
export interface NavSection {
  heading: string;
  pages: NavPage[];
}

export const NAV: NavSection[] = [
  { heading: 'Get started', pages: [{ title: 'Quick Start', href: '/quick-start/' }] },
  { heading: 'Try it', pages: [{ title: 'Playground', href: '/playground/' }] },
  { heading: 'Learn moveby', pages: [{ title: 'Scenes in moveby-lang', href: '/language/' }] },
  {
    heading: 'Reference',
    pages: [
      { title: 'The moveby command', href: '/reference/cli/' },
      { title: 'The road file', href: '/reference/road-file/' },
      { title: 'The atlas file and the font', href: '/reference/atlas-file/' },
      { title: 'Error codes', href: '/reference/errors/' }
    ]
  },
  { heading: 'More', pages: [{ title: 'Planned', href: '/planned/' }] }
];
