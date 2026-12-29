<script lang="ts">
  import Icon from '../components/base/Icon.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { formatDb } from '../layout/fader.ts'
  import type { Fader, Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Setup } from '../state/setup.svelte.ts'

  let { panel, setup }: { panel: Panel; setup: Setup } = $props()

  const namesOf = (plugins: Plugin[]) => plugins.map(({ name }) => panel.say(name)).join(t('listSeparator'))

  /** 裝置不在時不能知道音量。 */
  function levelOf(fader: Fader): string {
    const { groups } = panel.snapshot
    if (!groups[fader.group].online || fader.availability === 'absent') return t('pluginOffline')
    if (fader.mute) return t('setupMuted')
    return fader.db === null ? '—' : `${formatDb(fader.db === '-inf' ? -Infinity : fader.db)} dB`
  }
</script>

{#snippet name(key: string, original: string, label: string)}
  <input
    type="text"
    autocomplete="off"
    maxlength="40"
    aria-label="{label}: {original}"
    value={setup.nameOf(key, original)}
    oninput={(event) => setup.rename(key, event.currentTarget.value)}
    onblur={() => setup.settle(key)}
    onkeydown={(event) => event.key === 'Enter' && !event.isComposing && event.currentTarget.blur()}
  />
{/snippet}

<small>
  {t('setupFadersIntro')}
  {#if setup.automatic.length > 0}<br />{t('setupNoPicking', { name: namesOf(setup.automatic) })}{/if}
</small>

{#if setup.sources.length > 0}
  <h3>{t('setupSources')}</h3>
  <small>{t('setupSourcesNote', { name: namesOf(setup.picking) })}</small>
  {#each setup.sources as { key, original, fader } (key)}
    <div class="row">
      <span class="title"><Icon icon={panel.iconOf(fader.icon)} /><span class="note">{original}</span></span>
      {@render name(key, original, t('setupSources'))}
    </div>
  {/each}
{/if}

<h3>{t('setupPick')}</h3>
{#if setup.searching}
  <p class="note" role="status">{t('setupSearching')}</p>
{:else if setup.sources.length === 0}
  <p class="note" role="status">{t('setupNoRoutes')}</p>
{/if}
{#each setup.outputs as { group, faders } (group.id)}
  {const original = $derived(panel.say(group.defaultName))}
  <div class="output" data-setup-output={group.id}>
    {@render name(group.id, original, t('outputName'))}
    {#if setup.nameOf(group.id, original) !== original}<span class="note">{original}</span>{/if}
  </div>
  {#each faders as fader (fader.id)}
    <label class="row" data-setup-fader={fader.id}>
      <span class="title"><Icon icon={panel.iconOf(fader.icon)} /><span>{setup.titleOf(fader)}</span></span>
      <span class="level">
        {levelOf(fader)}
        <input
          type="checkbox"
          aria-label="{setup.titleOf(fader)} → {setup.nameOf(group.id, original)}"
          checked={setup.isPicked(fader.id)}
          onchange={(event) => setup.pick(fader.id, event.currentTarget.checked)}
        />
      </span>
    </label>
  {/each}
{/each}

<style>
  .row {
    --icon-size: 18px;

    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    min-height: 42px;
    border-bottom: 1px solid var(--line);
  }

  label {
    cursor: pointer;
  }

  .title,
  .level {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .title {
    min-width: 0;

    span {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }

  .level {
    flex: none;
    color: var(--dim);
  }

  .note {
    color: var(--dim);
    font-size: 12px;
  }

  p {
    margin: 4px 0 0;
  }

  .output {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 22px 0 2px;

    input {
      font-weight: 600;
    }

    .note {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }

  input[type='text'] {
    flex: none;
    width: min(240px, 46cqw);
    user-select: text;
  }
</style>
