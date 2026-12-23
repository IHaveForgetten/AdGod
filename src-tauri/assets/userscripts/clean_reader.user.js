// ==UserScript==
// @name         AdGod 精简阅读样式增强
// @namespace    https://adgod.local/userscripts
// @version      1.0.0
// @description  优化网页正文滚动流畅度并隐藏常见悬浮分享条与返回顶部挂件
// @match        *://*/*
// @exclude      *://localhost/*
// @run-at       document-end
// ==/UserScript==

(function () {
  'use strict';
  var style = document.createElement('style');
  style.id = 'adgod-clean-reader';
  style.textContent = '.floating-share-bar, .sticky-promo-footer, .newsletter-popup-overlay { display: none !important; }';
  (document.head || document.documentElement).appendChild(style);
})();
