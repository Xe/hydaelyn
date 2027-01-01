const fname = confext.build({
  name: "ingressd-config",
  description: "Hydaelyn ingressd node config",
  license: "CC0",
  version: "1.0.0",
  goarch: "all",

  extensionRelease: { id: "hydaelyn", level: "1", scope: "system" },
  build: ({ out }) => file.merge("./ingressd-config/etc", `${out}/etc`),
});
