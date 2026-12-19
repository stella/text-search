import { bunRules, bunTestRules, library } from "@stll/oxlint-config";
import {
  portableSafetyPluginSpecifiers,
  portableSafetyRules,
} from "@stll/oxlint-plugin";

export default library({
  jsPlugins: portableSafetyPluginSpecifiers,
  rules: {
    ...bunRules,
    ...portableSafetyRules,
    "require-atomic-updates": "error",
  },
  overrides: [
    {
      files: ["**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}"],
      rules: { ...portableSafetyRules, ...bunTestRules },
    },
  ],
});
