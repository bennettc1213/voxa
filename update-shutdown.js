const path = require('node:path');

const QUIT_FOR_UPDATE = '--voxa-quit-for-update';
const TARGET_EXECUTABLE = '--voxa-target-exe';

function hasUpdateQuitFlag(args) {
  return Array.isArray(args) && args.includes(QUIT_FOR_UPDATE);
}

function isUpdateQuitRequest(args, executablePath) {
  if (!hasUpdateQuitFlag(args)) return false;
  const targetIndex = args.indexOf(TARGET_EXECUTABLE);
  if (targetIndex < 0 || targetIndex + 1 >= args.length) return false;
  const target = args[targetIndex + 1];
  return typeof target === 'string' && target.length > 0
    && path.win32.resolve(target).toLowerCase() === path.win32.resolve(executablePath).toLowerCase();
}

function secondInstanceAction(args, executablePath) {
  if (!hasUpdateQuitFlag(args)) return 'show';
  return isUpdateQuitRequest(args, executablePath) ? 'quit' : 'ignore';
}

module.exports = { hasUpdateQuitFlag, isUpdateQuitRequest, secondInstanceAction };
