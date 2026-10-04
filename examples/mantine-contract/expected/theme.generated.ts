// sha256:7569789df15b76bb1be4f4c230949048a243d6505270317ba041a189d2755ece
import { Button, Card, createTheme } from '@mantine/core'

export const generatedTheme = createTheme({
  colors: {
    accent: ['#f2f0ff', '#e4dfff', '#c6bcff', '#a797ff', '#8c78ff', '#7b65fb', '#6246d9', '#5237c2', '#4735a8', '#33267a'],
  },
  primaryColor: 'accent',
  primaryShade: { light: 6, dark: 5 },
  fontFamily: 'Geist, system-ui, sans-serif',
  fontFamilyMonospace: '"Geist Mono", ui-monospace, monospace',
  headings: {
    fontFamily: 'Geist, system-ui, sans-serif',
    sizes: {
      h1: { fontSize: '1.85rem', fontWeight: '600', lineHeight: '1.25' },
      h2: { fontSize: '1.15rem', fontWeight: '600', lineHeight: '1.35' },
      h3: { fontSize: '1rem', fontWeight: '600', lineHeight: '1.4' },
    },
  },
  defaultRadius: 'md',
  radius: { sm: '6px', md: '10px', lg: '16px' },
  spacing: { sm: '8px', md: '16px', lg: '24px' },
  shadows: { sm: '0px 1px 2px 0px #16151f14' },
  breakpoints: { phone: '24.375em', tablet: '52.125em', desktop: '80em' },
  components: {
    Button: Button.extend({ defaultProps: { radius: 'md', fw: 500 } }),
    Card: Card.extend({ defaultProps: { padding: 'lg', radius: 'lg', withBorder: true } }),
  },
})
