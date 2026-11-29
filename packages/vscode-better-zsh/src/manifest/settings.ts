import { BETTER_ZSH_CONFIG, BETTER_ZSH_DISPLAY_NAME } from "../ids"

interface SettingMeta {
  readonly default: boolean | string
  readonly scope?: "machine" | "resource"
  readonly description?: string
  readonly markdownDescription?: string
}

/** `zshPath` value that disables every zsh invocation. */
export const ZSH_PATH_OFF = "off"

const setting = <const M extends SettingMeta>(suffix: string, meta: M) => ({
  key: `${BETTER_ZSH_CONFIG}.${suffix}`,
  ...meta,
})

export const settings = {
  // Per folder: a multi-root folder's own `.vscode/settings.json` applies.
  diagnosticsEnabled: setting("diagnostics.enabled", {
    scope: "resource",
    default: true,
    markdownDescription: `Report syntax errors found by \`zsh -n\`; takes effect only once \`#${BETTER_ZSH_CONFIG}.zshPath#\` is changed from its default, \`${ZSH_PATH_OFF}\`. This is the only use of the host zsh: when off, no zsh is spawned for these files.`,
  }),
  zshPath: setting("zshPath", {
    scope: "machine",
    default: ZSH_PATH_OFF,
    markdownDescription: `Absolute path to the zsh binary used for diagnostics. \`${ZSH_PATH_OFF}\` (the default) never runs zsh; leave empty to use \`zsh\` from PATH. Relative paths are rejected.`,
  }),
}

export type Setting = (typeof settings)[keyof typeof settings]

/** The JSON-schema type of each setting follows its default. */
export const configuration = {
  title: BETTER_ZSH_DISPLAY_NAME,
  properties: Object.fromEntries(
    Object.values(settings).map(({ key, ...meta }) => [
      key,
      { type: typeof meta.default, ...meta },
    ]),
  ),
}
