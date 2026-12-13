export const CHECKOUT_URL = 'https://buy.polar.sh/polar_cl_ki4SfbaMm3jp09FH7WtBEeASNhrByuuSRqFrd3ShZ2I'
export const MCP_URL = 'https://mcp.rustanything.ai/mcp'
export const PORTAL_URL = 'https://polar.sh/python-anything/portal'

export const PRO = { monthly: 19, yearly: 190 }
export const TEAM_SEAT = { monthly: 15, yearly: 150 }
export const LAUNCH = { code: 'LAUNCH9', monthly: 9 }

export function annualSaving(rate: typeof PRO) {
  return 12 * rate.monthly - rate.yearly
}
