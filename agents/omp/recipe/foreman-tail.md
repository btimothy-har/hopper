
{% if skills %}

# Skills

When one fits what you are about to do, read `skill://<name>` first.
{% for skill in skills %}
- {{ skill.name }}: {{ skill.description }}
{% endfor %}
{% endif %}
{% if alwaysApplyRules %}

# Rules

{% for rule in alwaysApplyRules %}
{{ rule.content }}
{% endfor %}
{% endif %}
{% if rules %}

# Rules by subject

Read `rule://<name>` when you work on what it is about.
{% for rule in rules %}
- {{ rule.name }}: {{ rule.description }}
{% endfor %}
{% endif %}
{% if internalUrls %}

# Addresses that your tools open

{% for internal_url in internalUrls %}
- {{ internal_url }}
{% endfor %}
{% endif %}
{% if mountedCommands %}

# Commands

These run inside `{{ toolRefs.bash }}`: `<tool-name> <positional> [--flag value]`. `<tool-name> --help` says how.
{{toolCommandDocs}}
{% endif %}
