// Reuse the same harness-specific settings for the live QA relay and isolated loopback runs.
import path from 'node:path';
import { env, root, write } from './profiles.mjs';

export function configureHarness(id, extra, { options, api, secret, claude, model }) {
  if (options.zen) return ['--model', options.zen];
  if (options.native) return id === 'hermes' && !options.oneshot ? ['--', '--source', 'cli'] : [];
  extra.OPENROUTER_API_KEY = secret;
  switch (id) {
    case 'claude_code':
      extra.ANTHROPIC_BASE_URL = api;
      extra.ANTHROPIC_AUTH_TOKEN = secret;
      extra.ANTHROPIC_API_KEY = '';
      extra.CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS = '1';
      return ['--model', claude];
    case 'codex':
      // An imported conversation has provider openai. Codex will not change provider
      // on resume. This variant needs a tool-rejecting /v1/responses test endpoint.
      if (options.resume && options['codex-readonly']) {
        if (!options.bridge) throw Error('Use a loopback test bridge with tool rejection');
        extra.OPENAI_BASE_URL = api + '/v1';
        extra.OPENAI_API_KEY = 'qa-local-only';
        write(
          path.join(env.CODEX_HOME, 'config.toml'),
          [
            'model_provider = "openai"',
            'openai_base_url = "' + api + '/v1"',
            'sandbox_mode = "read-only"',
            '',
          ].join('\n'),
        );
        return ['--model', model];
      }
      write(
        path.join(env.CODEX_HOME, 'config.toml'),
        [
          'model_provider = "qa"',
          'model = "' + model + '"',
          '[model_providers.qa]',
          'name = "OpenRouter"',
          'base_url = "' + api + '/v1"',
          'env_key = "OPENROUTER_API_KEY"',
          'wire_api = "responses"',
          'request_max_retries = 0',
          'stream_max_retries = 0',
          '',
        ].join('\n'),
      );
      return ['--model', model, '--provider', 'qa'];
    case 'opencode':
      write(path.join(env.XDG_CONFIG_HOME, 'opencode', 'opencode.json'), {
        autoupdate: false,
        share: 'disabled',
        model: 'qa/' + model,
        provider: {
          qa: {
            npm: '@ai-sdk/openai-compatible',
            name: 'QA',
            options: { baseURL: api + '/v1', apiKey: '{env:OPENROUTER_API_KEY}' },
            models: { [model]: { name: 'QA' } },
          },
        },
      });
      return ['--model', 'qa/' + model];
    case 'pi':
      write(path.join(env.PI_CODING_AGENT_DIR, 'models.json'), {
        providers: {
          openrouter: {
            baseUrl: api + '/v1',
            api: 'openai-completions',
            apiKey: 'OPENROUTER_API_KEY',
            models: [
              { id: model, name: 'QA', reasoning: false, input: ['text'], contextWindow: 64000, maxTokens: 256 },
            ],
          },
        },
      });
      write(path.join(env.PI_CODING_AGENT_DIR, 'settings.json'), {
        defaultProvider: 'openrouter',
        defaultModel: model,
        quietStartup: true,
      });
      return ['--provider', 'openrouter', '--model', model];
    case 'hermes':
      return options.bridge
        ? [
            '--',
            '--provider',
            'custom',
            '--base-url',
            api + '/v1',
            '--api-key',
            'qa-local-only',
            '-m',
            model,
            ...(options.oneshot ? [] : ['--source', 'cli']),
          ]
        : ['--provider', 'openrouter', '--model', model, ...(options.oneshot ? [] : ['--', '--source', 'cli'])];
    case 'deepseek_harness': {
      const patch = path.join(root, 'qa.patch.yml');
      write(
        patch,
        [
          '- id: llm-pi-ai',
          '  config:',
          '    providers:',
          '      qa:',
          '        apiKeyEnv: OPENROUTER_API_KEY',
          '        api: openai-completions',
          '        baseURL: ' + api + '/v1',
          '        models:',
          '          - id: ' + model,
          '- id: agent-default-model',
          '  config:',
          '    provider: qa',
          '    model: ' + model,
          '',
        ].join('\n'),
      );
      return ['--', '--patch', patch];
    }
    default:
      throw Error('Unsupported provider');
  }
}
