// Cloudflare Workers 配置文件（适用于 cf CLI：https://developers.cloudflare.com/cf/）
// 本地部署更新命令（在 website/ 目录）：cf deploy

export default {
  worker: {
    name: "git-account-manager",
    main: "./src/worker.js",
    compatibilityDate: "2026-12-15",
    observability: {
      enabled: true,
      traces: {
        enabled: true,
      },
    },
  },
};
