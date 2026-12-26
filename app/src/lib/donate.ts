// Where the Help and About cards lead, and the donation addresses.
//
// Every network a donor can pick carries its own address, so no chain can be
// offered without a wallet that lives on it. A single 0x address listed under
// Tron or Solana would send the money nowhere. donate.test.ts checks each
// address as far as its format allows.

import type { CryptoNetwork as ShownNetwork } from '@glimstone/core'

export const REPO = 'https://github.com/junkerderprovinz/knightsight'
export const DISCORD = 'https://discord.gg/XpMW5dgVRa'

/** PayPal's donation page, which stands in for the PayPal window wherever its wallet login cannot open a popup. */
export const PAYPAL = 'https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS'

/** The one Buy Me a Coffee page that allows framing. */
export const COFFEE_WIDGET = 'https://buymeacoffee.com/widget/page/junkerderprovinz?description=&color=%23FFDD00'

/**
 * The live PayPal app behind the PayPal window. Each plan costs 1 EUR a unit,
 * and a recurring donation subscribes to it with the amount as the quantity.
 */
export const PAYPAL_GIVING = {
  clientId: 'BAAbFqgNYfuCIBT_gwVE64oqj-E-jmxFiLaoR1yMIF9KK-CW16x5Pt2bSjBloqbTF4TvjFYw3ZTLnRP8_U',
  plans: { month: 'P-2ND5083133959702RNK2375A', year: 'P-2FN843952N550243RNK2375A' },
  currency: 'EUR',
}

/** One address and the chain it lives on, with the key of a line the donor has to read. */
export interface CryptoNetwork extends Omit<ShownNetwork, 'note'> {
  noteKey?: 'info.cryptoNoTag'
}

export interface CryptoCoin {
  /** Stable id, and the key @glimstone/core/cryptoMarks draws the mark by. */
  id: string
  symbol: string
  name: string
  networks: CryptoNetwork[]
}

const BTC = 'bc1q078lt57t4n5zq5md3knz3ythum0w78zmjw5eda'
/** One address for every EVM chain: the same key controls it on all of them. */
const EVM = '0xFF6726C5bd76C8FD6b6bE7Ea5CEd4621fde5e841'
const SOL = 'GrTyhSbZVArdaZAr3TqWDrkEGahomLtNZJ41qPLm3dHd'
const SUI = '0xa76677f71d107c9a957c2d1814b68027cbd4ad9dbf28d911a97fad5d2fc3a414'
const XRP = 'rwMK2nXqChT4JYWVypMypnpctDcM9jgWmG'
/** A Lightning address: the wallet resolves it to an invoice itself. */
const LN = 'junkerderprovinz@cake.cash'

const ETHEREUM = { id: 'ethereum', name: 'Ethereum', address: EVM }
const BASE = { id: 'base', name: 'Base', address: EVM }
const OPTIMISM = { id: 'optimism', name: 'Optimism', address: EVM }
const BSC = { id: 'bsc', name: 'BNB Smart Chain', address: EVM }
const SOLANA = { id: 'solana', name: 'Solana', address: SOL }

export const CRYPTO_COINS: CryptoCoin[] = [
  {
    id: 'btc',
    symbol: 'BTC',
    name: 'Bitcoin',
    networks: [
      { id: 'bitcoin', name: 'Bitcoin', address: BTC },
      { id: 'lightning', name: 'Lightning', address: LN },
    ],
  },
  // Native ETH only. ETH on BNB Smart Chain is a bridged token.
  { id: 'eth', symbol: 'ETH', name: 'Ethereum', networks: [ETHEREUM, BASE, OPTIMISM] },
  { id: 'usdt', symbol: 'USDT', name: 'Tether', networks: [ETHEREUM, BSC, SOLANA] },
  { id: 'usdc', symbol: 'USDC', name: 'USD Coin', networks: [ETHEREUM, BASE, SOLANA] },
  { id: 'bnb', symbol: 'BNB', name: 'BNB', networks: [BSC] },
  { id: 'sol', symbol: 'SOL', name: 'Solana', networks: [SOLANA] },
  { id: 'sui', symbol: 'SUI', name: 'Sui', networks: [{ id: 'sui', name: 'Sui', address: SUI }] },
  {
    id: 'xrp',
    symbol: 'XRP',
    name: 'XRP',
    networks: [
      // Exchanges often demand a destination tag. This self-custody account
      // has RequireDest off, so the note says none is needed.
      { id: 'xrpl', name: 'XRP Ledger', address: XRP, noteKey: 'info.cryptoNoTag' },
    ],
  },
]

/**
 * Which wallet each chain must resolve to. Written out by hand rather than
 * derived from the list, so the test cannot agree with a mistake in it.
 */
export const ADDRESS_BY_CHAIN: Record<string, string> = {
  bitcoin: BTC,
  lightning: LN,
  ethereum: EVM,
  base: EVM,
  optimism: EVM,
  bsc: EVM,
  solana: SOL,
  sui: SUI,
  xrpl: XRP,
}
