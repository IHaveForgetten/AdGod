// ==UserScript==
// @name         AdGod 页面广告占位清理助手
// @namespace    https://adgod.local/userscripts
// @version      1.0.0
// @description  自动移除被拦截后残留的空白广告容器与弹窗遮罩节点，提升阅读体验
// @match        *://*/*
// @run-at       document-end
// ==/UserScript==

(function () {
  'use strict';
  var selectors = [
    '.ad-placeholder',
    '.adgod-test-ad',
    'ins.adsbygoogle[data-ad-status="unfilled"]'
  ];
  function cleanEmptyAds() {
    for (var i = 0; i < selectors.length; i++) {
      var nodes = document.querySelectorAll(selectors[i]);
      for (var j = 0; j < nodes.length; j++) {
        nodes[j].style.setProperty('display', 'none', 'important');
        nodes[j].setAttribute('data-adgod-hidden', '1');
      }
    }
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', cleanEmptyAds, { once: true });
  } else {
    cleanEmptyAds();
  }
})();
