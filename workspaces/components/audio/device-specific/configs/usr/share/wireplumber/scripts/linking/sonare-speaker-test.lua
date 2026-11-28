local linking = require ("linking-utils")
local filters = require ("filter-utils")
local common = require ("common-utils")

SimpleEventHook {
  name = "linking/sonare-speaker-test",
  after = "linking/get-filter-from-target",
  before = "linking/prepare-link",
  interests = {
    EventInterest {
      Constraint { "event.type", "=", "select-target" },
    },
  },
  execute = function (event)
    local _, _, stream, _, _, target = linking:unwrap_select_target_event (event)
    if not target or target.properties ["node.name"] ~= "sonare" then
      return
    end

    local props = stream:get_associated_proxy ("node").properties
    if props ["application.id"] ~= "org.gnome.VolumeControl" or
        props ["media.role"] ~= "Test" or
        not common.parseBool (props ["stream.dont-remix"]) then
      return
    end

    -- При проверке отдельного канала нужен четырёхканальный выход.
    local direction = common.getTargetDirection (stream.properties)
    local speakers = filters.get_filter_target (direction, "sonare")
    if speakers and speakers.properties ["node.name"] ==
        "alsa_output.platform-sound.HiFi__Speaker__sink" then
      event:set_data ("target", speakers)
    end
  end,
}:register ()
