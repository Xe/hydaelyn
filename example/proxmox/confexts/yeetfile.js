const fname = confext.build({
  name: "ingressd-config",
  description: "Hydaelyn ingressd node config",
  license: "CC0",
  version: "1.0.0",
  goarch: "all",

  build: (out) => {
    $`mkdir -p ${out}/etc`;
    $`cp -vrf ./ingressd-config/etc/motd ${out}/etc/motd`;
    $`cp -vrf ./ingressd-config/etc/ingressd ${out}/etc/ingressd`;
  },
});
// cachebuster 247daa2d-eb0a-4c9a-b261-e3069ccd4314

